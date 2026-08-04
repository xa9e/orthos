#[derive(Debug, Copy, Clone)]
struct ErykhCardinalSeed {
    collective_lemma: &'static str,
    cardinal_lemma: &'static str,
    cardinal_form: &'static str,
}

fn collective_feminine_erykh_preposition_issues(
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
            || registry.lookup(preposition.text).is_empty()
        {
            continue;
        }

        let collective_readings = ctx.morph.analyze(collective.text);
        let Some(seed) = erykh_cardinal_seed(collective.text, &collective_readings) else {
            continue;
        };
        let collective_cases = collective_readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        let noun_readings = ctx
            .morph
            .analyze(noun.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        let licensed = noun_readings
            .iter()
            .filter(|analysis| {
                analysis.features.number == Some(crate::morph::Number::Plural)
                    && analysis.features.animacy == Some(crate::morph::Animacy::Animate)
                    && analysis.features.case.is_some_and(|case| {
                        registry.allows_case(preposition.text, case)
                            == crate::morph::MorphCompatibility::Compatible
                            && collective_cases.iter().any(|expected| {
                                crate::morph::case_compatibility(Some(*expected), Some(case))
                                    == crate::morph::MorphCompatibility::Compatible
                            })
                    })
            })
            .collect::<Vec<_>>();
        if licensed.is_empty()
            || licensed.iter().any(|analysis| {
                analysis.features.normalized_tags.contains("ms_f")
                    || analysis.features.gender != Some(crate::morph::Gender::Feminine)
            })
        {
            continue;
        }
        let resolved_cases = licensed
            .iter()
            .filter_map(|analysis| canonical_government_case(analysis.features.case?))
            .collect::<BTreeSet<_>>();
        if resolved_cases.is_empty()
            || resolved_cases.iter().any(|case| {
                !matches!(
                    case,
                    crate::morph::Case::Genitive | crate::morph::Case::Prepositional
                )
            })
        {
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
            "resolved_cases",
            format_case_set(&resolved_cases),
            Some(noun.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "CollectiveNumeralFeminineNoun".to_string(),
            expected: vec![
                "CardinalNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
            ],
            observed: vec![
                "CollectiveNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
            ],
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    out
}

fn erykh_cardinal_seed(
    surface: &str,
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<ErykhCardinalSeed> {
    if analyses.is_empty()
        || analyses.iter().any(|analysis| {
            analysis.pos != PartOfSpeech::Numeral
                || !analysis.features.normalized_tags.contains("coll")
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
    let (collective_lemma, cardinal_lemma, cardinal_form) =
        match (lower_ru(surface).as_str(), lemmas.iter().next()?.as_str()) {
            ("пятерых", "пятеро") => ("пятеро", "пять", "пяти"),
            ("шестерых", "шестеро") => ("шестеро", "шесть", "шести"),
            ("семерых", "семеро") => ("семеро", "семь", "семи"),
            ("восьмерых", "восьмеро") => ("восьмеро", "восемь", "восьми"),
            ("девятерых", "девятеро") => ("девятеро", "девять", "девяти"),
            ("десятерых", "десятеро") => ("десятеро", "десять", "десяти"),
            _ => return None,
        };
    Some(ErykhCardinalSeed {
        collective_lemma,
        cardinal_lemma,
        cardinal_form,
    })
}

fn canonical_government_case(case: crate::morph::Case) -> Option<crate::morph::Case> {
    match case {
        crate::morph::Case::Partitive => Some(crate::morph::Case::Genitive),
        crate::morph::Case::Locative => Some(crate::morph::Case::Prepositional),
        crate::morph::Case::Genitive | crate::morph::Case::Prepositional => Some(case),
        crate::morph::Case::Nominative
        | crate::morph::Case::Dative
        | crate::morph::Case::Accusative
        | crate::morph::Case::Instrumental
        | crate::morph::Case::Vocative => Some(case),
    }
}
