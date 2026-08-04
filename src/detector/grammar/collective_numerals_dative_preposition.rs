#[derive(Debug, Copy, Clone)]
struct DativeCollectiveCardinalSeed {
    collective_lemma: &'static str,
    cardinal_lemma: &'static str,
    cardinal_form: &'static str,
}

fn collective_feminine_dative_preposition_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Vec<Issue> {
    let mut out = Vec::new();
    let registry = crate::morph::PrepositionGovernmentRegistry::russian_seed();

    for window in ctx.tokens().windows(5) {
        let [preposition, left_gap, collective, right_gap, noun] = window else {
            continue;
        };
        if preposition.kind != TokenKind::Word
            || left_gap.kind != TokenKind::Whitespace
            || collective.kind != TokenKind::Word
            || right_gap.kind != TokenKind::Whitespace
            || noun.kind != TokenKind::Word
            || left_gap.text.contains(['\n', '\r'])
            || right_gap.text.contains(['\n', '\r'])
            || !preposition_uniquely_licenses_dative(preposition.text, &registry)
        {
            continue;
        }

        let collective_readings = ctx.morph.analyze(collective.text);
        let Some(seed) = dative_collective_cardinal_seed(collective.text, &collective_readings)
        else {
            continue;
        };
        let noun_readings = ctx
            .morph
            .analyze(noun.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        if !feminine_animate_dative_shape(&noun_readings) {
            continue;
        }

        let span = Span::new(collective.span.start, noun.span.end);
        let replacement = Some(format!(
            "{}{}{}",
            match_case(collective.text, seed.cardinal_form),
            right_gap.text,
            noun.text
        ));
        let proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::QuantityConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "preposition",
            preposition.text,
            Some(preposition.span),
        ))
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
            seed.collective_lemma,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "target_cardinal_lemma",
            seed.cardinal_lemma,
            Some(collective.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "resolved_case",
            "dative",
            Some(noun.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "CollectiveNumeralFeminineNoun".to_string(),
            expected: vec![
                "CardinalNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
                "DativePrepositionComplement".to_string(),
            ],
            observed: vec![
                "CollectiveNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
                "DativePrepositionComplement".to_string(),
            ],
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    out
}

fn preposition_uniquely_licenses_dative(
    surface: &str,
    registry: &crate::morph::PrepositionGovernmentRegistry,
) -> bool {
    let allowed_cases = registry
        .lookup(surface)
        .iter()
        .flat_map(|entry| entry.allowed_cases.iter().copied())
        .collect::<BTreeSet<_>>();
    allowed_cases == BTreeSet::from([crate::morph::Case::Dative])
}

fn dative_collective_cardinal_seed(
    surface: &str,
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<DativeCollectiveCardinalSeed> {
    let lemmas = analyses
        .iter()
        .filter(|analysis| {
            analysis.pos == PartOfSpeech::Numeral
                && analysis.features.normalized_tags.contains("coll")
                && analysis.features.case == Some(crate::morph::Case::Dative)
        })
        .map(|analysis| lower_ru(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if lemmas.len() != 1 {
        return None;
    }

    match (lower_ru(surface).as_str(), lemmas.iter().next()?.as_str()) {
        ("двоим", "двое") => Some(DativeCollectiveCardinalSeed {
            collective_lemma: "двое",
            cardinal_lemma: "два",
            cardinal_form: "двум",
        }),
        ("троим", "трое") => Some(DativeCollectiveCardinalSeed {
            collective_lemma: "трое",
            cardinal_lemma: "три",
            cardinal_form: "трём",
        }),
        _ => None,
    }
}

fn feminine_animate_dative_shape(analyses: &[crate::morph::MorphAnalysis]) -> bool {
    let relevant = analyses
        .iter()
        .filter(|analysis| {
            analysis.features.number == Some(crate::morph::Number::Plural)
                && analysis.features.case == Some(crate::morph::Case::Dative)
                && analysis.features.animacy == Some(crate::morph::Animacy::Animate)
        })
        .collect::<Vec<_>>();
    !relevant.is_empty()
        && relevant.iter().all(|analysis| {
            !analysis.features.normalized_tags.contains("ms_f")
                && analysis.features.gender == Some(crate::morph::Gender::Feminine)
        })
}
