fn poltora_oblique_agreement_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Vec<Issue> {
    let mut out = Vec::new();

    for window in ctx.tokens().windows(3) {
        let [numeral, gap, noun] = window else { continue; };
        if numeral.kind != TokenKind::Word
            || gap.kind != TokenKind::Whitespace
            || noun.kind != TokenKind::Word
            || gap.text.contains(['\n', '\r'])
        {
            continue;
        }

        let numeral_readings = ctx.morph.analyze(numeral.text);
        if numeral_readings.is_empty()
            || !numeral_readings.iter().all(is_oblique_poltora_analysis)
        {
            continue;
        }
        let numeral_cases = numeral_readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        let noun_readings = ctx
            .morph
            .analyze(noun.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        let compatible = noun_readings
            .iter()
            .filter(|analysis| {
                analysis.features.case.is_some_and(|case| {
                    numeral_cases.iter().any(|expected| {
                        crate::morph::case_compatibility(Some(*expected), Some(case))
                            == crate::morph::MorphCompatibility::Compatible
                    })
                })
            })
            .collect::<Vec<_>>();
        if compatible.is_empty()
            || compatible
                .iter()
                .any(|analysis| analysis.features.number == Some(crate::morph::Number::Plural))
            || compatible
                .iter()
                .any(|analysis| analysis.features.number != Some(crate::morph::Number::Singular))
        {
            continue;
        }

        let replacement_form = unique_oblique_poltora_noun_replacement(ctx, noun.text, &compatible);
        let replacement = replacement_form.map(|form| {
            format!("{}{}{}", numeral.text, gap.text, match_case(noun.text, &form))
        });
        let span = Span::new(numeral.span.start, noun.span.end);
        let proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::QuantityConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "numeral_token",
            numeral.text,
            Some(numeral.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "noun_token",
            noun.text,
            Some(noun.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "numeral_cases",
            format_case_set(&numeral_cases),
            Some(numeral.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "PoltoraObliqueNumberAgreement".to_string(),
            expected: vec!["Plural".to_string()],
            observed: vec!["Singular".to_string()],
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    out
}

fn is_oblique_poltora_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos == PartOfSpeech::Numeral
        && lower_ru(&analysis.lemma) == "полтора"
        && analysis.features.gender.is_none()
        && matches!(
            analysis.features.case,
            Some(
                crate::morph::Case::Genitive
                    | crate::morph::Case::Dative
                    | crate::morph::Case::Instrumental
                    | crate::morph::Case::Prepositional
            )
        )
}

fn unique_oblique_poltora_noun_replacement(
    ctx: &DetectorContext<'_>,
    surface: &str,
    observed_readings: &[&crate::morph::MorphAnalysis],
) -> Option<String> {
    let mut candidates = BTreeSet::new();

    for observed in observed_readings {
        let observed_case = observed.features.case?;
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if candidate.pos != PartOfSpeech::Noun
                || candidate.features.number != Some(crate::morph::Number::Plural)
                || crate::morph::case_compatibility(
                    candidate.features.case,
                    Some(observed_case),
                ) != crate::morph::MorphCompatibility::Compatible
                || !same_dictionary_ref(candidate.lemma_id.as_ref(), observed.lemma_id.as_ref())
                || !same_dictionary_ref(
                    candidate.paradigm_id.as_ref(),
                    observed.paradigm_id.as_ref(),
                )
                || lower_ru(&candidate.form) == lower_ru(surface)
            {
                continue;
            }
            candidates.insert(candidate.form);
        }
    }

    (candidates.len() == 1).then(|| candidates.into_iter().next()).flatten()
}

fn format_case_set(cases: &BTreeSet<crate::morph::Case>) -> String {
    cases
        .iter()
        .map(|case| format!("{case:?}"))
        .collect::<Vec<_>>()
        .join("|")
}
