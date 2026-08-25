#[derive(Debug, Copy, Clone)]
struct DirectCollectiveCardinalSeed {
    collective_lemma: &'static str,
    cardinal_lemma: &'static str,
    cardinal_form: &'static str,
}

#[derive(Debug, Clone)]
struct CollectiveCardinalTarget {
    numeral_lemma: &'static str,
    noun_form: String,
    noun_lemma: String,
}

fn collective_feminine_noun_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
    let mut out = Vec::new();

    for window in ctx.tokens().windows(3) {
        let [collective, gap, noun] = window else { continue; };
        if collective.kind != TokenKind::Word
            || gap.kind != TokenKind::Whitespace
            || noun.kind != TokenKind::Word
            || gap.text.contains(['\n', '\r'])
        {
            continue;
        }

        let collective_readings = ctx.morph.analyze(collective.text);
        let Some(cardinal_seed) = direct_collective_cardinal_seed(&collective_readings) else {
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
        let Some(target) = unique_collective_cardinal_target(
            ctx,
            cardinal_seed.cardinal_lemma,
            &noun_readings,
        ) else {
            continue;
        };
        let cardinal_form = match_case(collective.text, cardinal_seed.cardinal_form);

        let span = Span::new(collective.span.start, noun.span.end);
        let replacement = Some(format!(
            "{}{}{}",
            cardinal_form,
            gap.text,
            match_case(noun.text, &target.noun_form)
        ));
        let proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::QuantityConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "collective_token",
            collective.text,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "noun_token",
            noun.text,
            Some(noun.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "collective_lemma",
            cardinal_seed.collective_lemma,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "target_cardinal_lemma",
            target.numeral_lemma,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "noun_lemma",
            &target.noun_lemma,
            Some(noun.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "CollectiveNumeralFeminineNoun".to_string(),
            expected: vec!["CardinalNumeral".to_string(), "FeminineAnimateNoun".to_string()],
            observed: vec!["CollectiveNumeral".to_string(), "FeminineAnimateNoun".to_string()],
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    out.extend(collective_feminine_range_issues(rule, ctx, message));
    out.extend(collective_feminine_modified_many_issues(rule, ctx, message));
    out.extend(collective_feminine_oblique_issues(rule, ctx, message));
    out.extend(collective_feminine_dative_preposition_issues(rule, ctx, message));
    out.extend(collective_feminine_erykh_preposition_issues(rule, ctx, message));
    out.extend(collective_feminine_erykh_verb_accusative_issues(rule, ctx, message));
    Ok(out)
}

fn direct_collective_cardinal_seed(
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<DirectCollectiveCardinalSeed> {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            analysis.pos != PartOfSpeech::Numeral
                || !analysis.features.normalized_tags.contains("coll")
                || !matches!(
                    analysis.features.case,
                    Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
                )
        })
    {
        return None;
    }
    let lemmas = analyses
        .iter()
        .map(|analysis| lower_ru(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if lemmas.len() != 1 {
        return None;
    }
    match lemmas.iter().next()?.as_str() {
        "двое" => Some(DirectCollectiveCardinalSeed {
            collective_lemma: "двое",
            cardinal_lemma: "два",
            cardinal_form: "две",
        }),
        "трое" => Some(DirectCollectiveCardinalSeed {
            collective_lemma: "трое",
            cardinal_lemma: "три",
            cardinal_form: "три",
        }),
        _ => None,
    }
}

fn feminine_animate_collective_shape(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    let relevant = analyses
        .iter()
        .filter(|analysis| {
            !analysis.features.normalized_tags.contains("ms_f")
                && analysis.features.animacy == Some(crate::morph::Animacy::Animate)
                && analysis.features.number == Some(crate::morph::Number::Plural)
                && matches!(
                    analysis.features.case,
                    Some(crate::morph::Case::Genitive | crate::morph::Case::Accusative)
                )
        })
        .collect::<Vec<_>>();
    !relevant.is_empty()
        && relevant
            .iter()
            .all(|analysis| analysis.features.gender == Some(crate::morph::Gender::Feminine))
}

fn unique_collective_cardinal_target(
    ctx: &DetectorContext<'_>,
    cardinal_lemma: &'static str,
    noun_readings: &[crate::morph::MorphAnalysis],
) -> Option<CollectiveCardinalTarget> {
    let mut targets = BTreeMap::<
        (String, Option<crate::morph::LemmaId>, Option<crate::morph::ParadigmId>),
        CollectiveCardinalTarget,
    >::new();

    for observed in noun_readings.iter().filter(|analysis| {
        !analysis.features.normalized_tags.contains("ms_f")
            && analysis.features.gender == Some(crate::morph::Gender::Feminine)
            && analysis.features.animacy == Some(crate::morph::Animacy::Animate)
            && analysis.features.number == Some(crate::morph::Number::Plural)
            && matches!(
                analysis.features.case,
                Some(crate::morph::Case::Genitive | crate::morph::Case::Accusative)
            )
    }) {
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if candidate.pos != PartOfSpeech::Noun
                || candidate.features.gender != Some(crate::morph::Gender::Feminine)
                || candidate.features.animacy != Some(crate::morph::Animacy::Animate)
                || candidate.features.number != Some(crate::morph::Number::Singular)
                || candidate.features.case != Some(crate::morph::Case::Genitive)
                || !same_dictionary_ref(candidate.lemma_id.as_ref(), observed.lemma_id.as_ref())
                || !same_dictionary_ref(
                    candidate.paradigm_id.as_ref(),
                    observed.paradigm_id.as_ref(),
                )
            {
                continue;
            }
            let key = (
                lower_ru(&candidate.form),
                candidate.lemma_id.clone(),
                candidate.paradigm_id.clone(),
            );
            targets.entry(key).or_insert_with(|| CollectiveCardinalTarget {
                numeral_lemma: cardinal_lemma,
                noun_form: candidate.form.clone(),
                noun_lemma: candidate.lemma.clone(),
            });
        }
    }

    (targets.len() == 1).then(|| targets.into_values().next()).flatten()
}
