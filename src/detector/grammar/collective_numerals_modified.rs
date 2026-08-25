#[derive(Debug, Copy, Clone)]
struct ModifiedCollectiveSeed {
    cardinal_lemma: &'static str,
    cardinal_form: &'static str,
    noun_target: DirectCollectiveNounTarget,
}

fn collective_feminine_modified_many_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Vec<Issue> {
    let tokens = ctx.tokens();
    let mut out = Vec::new();

    for modifier_count in 1..=2usize {
        let width = modifier_count * 2 + 3;
        if tokens.len() < width {
            continue;
        }
        for start in 0..=tokens.len() - width {
            let window = &tokens[start..start + width];
            let collective = &window[0];
            let noun = &window[width - 1];
            if collective.kind != TokenKind::Word
                || noun.kind != TokenKind::Word
                || !bounded_collective_modifier_shape(window, modifier_count)
            {
                continue;
            }

            let Some(seed) = modified_collective_seed(&ctx.morph.analyze(collective.text)) else {
                continue;
            };

            let noun_readings = ctx
                .morph
                .analyze(noun.text)
                .into_iter()
                .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
                .collect::<Vec<_>>();
            if !feminine_animate_collective_shape(&noun_readings) {
                continue;
            }
            let modifiers = (0..modifier_count)
                .map(|index| &window[2 + index * 2])
                .collect::<Vec<_>>();
            if !modifiers
                .iter()
                .all(|modifier| collective_modifier_head_agreement_is_proven(ctx, modifier, noun))
            {
                continue;
            }

            let noun_form = match seed.noun_target {
                DirectCollectiveNounTarget::GenitiveSingular => {
                    let Some(target) = unique_collective_cardinal_target(
                        ctx,
                        seed.cardinal_lemma,
                        &noun_readings,
                    ) else {
                        continue;
                    };
                    match_case(noun.text, &target.noun_form)
                }
                DirectCollectiveNounTarget::PreserveGenitivePlural => noun.text.to_owned(),
            };
            let span = Span::new(collective.span.start, noun.span.end);
            let replacement = format!(
                "{}{}{}",
                match_case(collective.text, seed.cardinal_form),
                &ctx.text[collective.span.end..noun.span.start],
                noun_form,
            );
            let proof = modified_collective_proof(
                collective,
                &modifiers,
                noun,
                seed.cardinal_lemma,
                seed.noun_target,
                span,
            );
            let mut issue = mk_issue(rule, ctx, span, message.to_owned(), Some(replacement));
            issue.proof = Some(proof);
            out.push(issue);
        }
    }

    out
}

fn modified_collective_seed(
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<ModifiedCollectiveSeed> {
    if let Some(seed) = direct_collective_cardinal_seed(analyses) {
        return Some(ModifiedCollectiveSeed {
            cardinal_lemma: seed.cardinal_lemma,
            cardinal_form: seed.cardinal_form,
            noun_target: DirectCollectiveNounTarget::GenitiveSingular,
        });
    }
    direct_collective_range_seed(analyses).map(|seed| ModifiedCollectiveSeed {
        cardinal_lemma: seed.cardinal_lemma,
        cardinal_form: seed.cardinal_form,
        noun_target: seed.noun_target,
    })
}

fn bounded_collective_modifier_shape(window: &[Token<'_>], modifier_count: usize) -> bool {
    let expected_width = modifier_count * 2 + 3;
    window.len() == expected_width
        && (0..=modifier_count).all(|index| {
            let gap = &window[1 + index * 2];
            gap.kind == TokenKind::Whitespace && !gap.text.contains(['\n', '\r'])
        })
        && (0..modifier_count).all(|index| window[2 + index * 2].kind == TokenKind::Word)
}

fn modified_collective_proof(
    collective: &Token<'_>,
    modifiers: &[&Token<'_>],
    noun: &Token<'_>,
    cardinal_lemma: &str,
    noun_target: DirectCollectiveNounTarget,
    span: Span,
) -> crate::syntax::DiagnosticProof {
    let mut proof = crate::syntax::DiagnosticProof::new(
        crate::syntax::DiagnosticProofKind::QuantityConflict,
        crate::syntax::SyntaxConfidence::Strong,
    )
    .with_fact(crate::syntax::DiagnosticFact::new(
        "collective_token",
        collective.text,
        Some(collective.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "modifier_count",
        modifiers.len().to_string(),
        Some(Span::new(
            modifiers.first().expect("at least one modifier").span.start,
            modifiers.last().expect("at least one modifier").span.end,
        )),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "noun_token",
        noun.text,
        Some(noun.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "target_cardinal_lemma",
        cardinal_lemma,
        Some(collective.span),
    ))
    .with_fact(crate::syntax::DiagnosticFact::new(
        "noun_target",
        match noun_target {
            DirectCollectiveNounTarget::GenitiveSingular => "GenitiveSingular",
            DirectCollectiveNounTarget::PreserveGenitivePlural => "GenitivePlural",
        },
        Some(noun.span),
    ));
    for modifier in modifiers {
        proof = proof.with_fact(crate::syntax::DiagnosticFact::new(
            "modifier_head_compatibility",
            format!("{}=>{}", modifier.text, noun.text),
            Some(Span::new(modifier.span.start, noun.span.end)),
        ));
    }
    proof.with_conflict(crate::syntax::DiagnosticConflict {
        kind: "CollectiveNumeralModifiedFeminineNoun".to_owned(),
        expected: vec![
            "CardinalNumeral".to_owned(),
            "BoundedAttributiveGroup".to_owned(),
            "FeminineAnimateNoun".to_owned(),
        ],
        observed: vec![
            "CollectiveNumeral".to_owned(),
            "BoundedAttributiveGroup".to_owned(),
            "FeminineAnimateNoun".to_owned(),
        ],
        span,
    })
}

fn collective_modifier_head_agreement_is_proven(
    ctx: &DetectorContext<'_>,
    modifier: &Token<'_>,
    noun: &Token<'_>,
) -> bool {
    let heads = crate::syntax::project_proven_attributive_head_analyses(
        noun,
        ctx.morph.analyze(noun.text),
    );
    if heads.is_empty() {
        return false;
    }
    let modifiers = crate::syntax::project_bounded_attributive_modifier_analyses(
        modifier,
        ctx.morph.analyze(modifier.text),
        &heads,
    );
    if modifiers.is_empty() {
        return false;
    }
    modifiers.iter().any(|modifier_analysis| {
        modifier_analysis.features.number == Some(crate::morph::Number::Plural)
            && matches!(
                modifier_analysis.features.case,
                Some(crate::morph::Case::Genitive)
            )
            && heads.iter().any(|head| {
                head.features.number == Some(crate::morph::Number::Plural)
                    && matches!(
                        head.features.case,
                        Some(crate::morph::Case::Genitive)
                    )
                    && crate::morph::adj_noun_agreement_check(modifier_analysis, head).compatibility
                        == crate::morph::MorphCompatibility::Compatible
            })
    })
}
