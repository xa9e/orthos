fn collective_feminine_erykh_verb_accusative_issues(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Vec<Issue> {
    let mut out = Vec::new();

    for window in ctx.tokens().windows(3) {
        let [collective, gap, noun] = window else {
            continue;
        };
        if collective.kind != TokenKind::Word
            || gap.kind != TokenKind::Whitespace
            || noun.kind != TokenKind::Word
            || gap.text.contains(['\n', '\r'])
        {
            continue;
        }

        let collective_readings = ctx.morph.analyze(collective.text);
        let Some(seed) = erykh_cardinal_seed(collective.text, &collective_readings) else {
            continue;
        };
        let Some(cardinal_form) = erykh_accusative_cardinal_form(seed.cardinal_lemma) else {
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

        let Some(frame) = ctx
            .fact_store()
            .government_frames()
            .iter()
            .find(|frame| {
                frame.kind == crate::syntax::GovernmentFrameKind::Verb
                    && frame.source == crate::syntax::GovernmentFrameSource::VerbValencySeed
                    && frame.dependent.token.span == noun.span
                    && frame.compatibility == crate::morph::MorphCompatibility::Compatible
                    && frame.confidence == crate::syntax::SyntaxConfidence::Strong
                    && frame.blockers.is_empty()
                    && frame.expected_cases.as_slice()
                        == [crate::morph::Case::Accusative]
                    && frame.model_ref.as_ref().is_some_and(|model_ref| {
                        model_ref.complement_kind()
                            == Some(crate::morph::VerbGovernmentComplementKind::DirectObject)
                    })
            })
        else {
            continue;
        };

        let span = Span::new(collective.span.start, noun.span.end);
        let replacement = Some(format!(
            "{}{}{}",
            match_case(collective.text, cardinal_form),
            gap.text,
            noun.text
        ));
        let proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::QuantityConflict,
            crate::syntax::SyntaxConfidence::Strong,
        )
        .with_fact(crate::syntax::DiagnosticFact::new(
            "verb_governor",
            frame.governor.token.text,
            Some(frame.governor.token.span),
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
            "accusative",
            Some(noun.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "CollectiveNumeralFeminineNoun".to_string(),
            expected: vec![
                "CardinalNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
                "AccusativeDirectObject".to_string(),
            ],
            observed: vec![
                "CollectiveNumeral".to_string(),
                "FeminineAnimateNoun".to_string(),
                "AccusativeDirectObject".to_string(),
            ],
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    out
}

fn erykh_accusative_cardinal_form(cardinal_lemma: &str) -> Option<&'static str> {
    match cardinal_lemma {
        "пять" => Some("пять"),
        "шесть" => Some("шесть"),
        "семь" => Some("семь"),
        "восемь" => Some("восемь"),
        "девять" => Some("девять"),
        "десять" => Some("десять"),
        _ => None,
    }
}
