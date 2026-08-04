#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ObaObeGenderClass {
    Feminine,
    MasculineOrNeuter,
}

impl ObaObeGenderClass {
    fn label(self) -> &'static str {
        match self {
            Self::Feminine => "Feminine",
            Self::MasculineOrNeuter => "MasculineOrNeuter",
        }
    }
}

fn oba_obe_gender_agreement_basic_detector(
    rule: &Rule,
    ctx: &DetectorContext<'_>,
    message: &str,
) -> Result<Vec<Issue>> {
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
            || !numeral_readings.iter().all(is_oba_obe_numeral_analysis)
        {
            continue;
        }
        let noun_readings = ctx
            .morph
            .analyze(noun.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        if noun_readings.is_empty()
            || !oba_obe_pair_shape_is_supported(&numeral_readings, &noun_readings)
        {
            continue;
        }

        let Some(observed_gender) = oba_obe_gender_class(&numeral_readings) else {
            continue;
        };
        let Some(expected_gender) = oba_obe_gender_class(&noun_readings) else {
            continue;
        };
        if observed_gender == expected_gender {
            continue;
        }

        let span = Span::new(numeral.span.start, noun.span.end);
        let replacement = oba_obe_counterpart_replacement(
            ctx,
            numeral.text,
            &numeral_readings,
            expected_gender,
        )
        .map(|form| format!("{}{}", form, &ctx.text[numeral.span.end..noun.span.end]));
        let proof = crate::syntax::DiagnosticProof::new(
            crate::syntax::DiagnosticProofKind::AgreementConflict,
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
            "numeral_lemma",
            "оба",
            Some(numeral.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "noun_gender_class",
            expected_gender.label(),
            Some(noun.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "ObaObeGenderAgreement".to_string(),
            expected: vec![expected_gender.label().to_string()],
            observed: vec![observed_gender.label().to_string()],
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    Ok(out)
}

fn is_oba_obe_numeral_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos == PartOfSpeech::Numeral && lower_ru(&analysis.lemma) == "оба"
}

fn oba_obe_gender_class(
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<ObaObeGenderClass> {
    let mut class = None;
    for analysis in analyses {
        let current = match analysis.features.gender? {
            crate::morph::Gender::Feminine => ObaObeGenderClass::Feminine,
            crate::morph::Gender::Masculine | crate::morph::Gender::Neuter => {
                ObaObeGenderClass::MasculineOrNeuter
            }
            crate::morph::Gender::Common => return None,
        };
        match class {
            Some(previous) if previous != current => return None,
            None => class = Some(current),
            _ => {}
        }
    }
    class
}

fn oba_obe_pair_shape_is_supported(
    numeral_readings: &[crate::morph::MorphAnalysis],
    noun_readings: &[crate::morph::MorphAnalysis],
) -> bool {
    let numeral_cases = numeral_readings
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    if numeral_cases.contains(&crate::morph::Case::Nominative) {
        return noun_readings.iter().any(|analysis| {
            analysis.features.number == Some(crate::morph::Number::Singular)
                && analysis.features.case == Some(crate::morph::Case::Genitive)
        });
    }

    noun_readings.iter().any(|analysis| {
        analysis.features.number == Some(crate::morph::Number::Plural)
            && analysis
                .features
                .case
                .is_some_and(|case| numeral_cases.contains(&case))
    })
}

fn oba_obe_counterpart_replacement(
    ctx: &DetectorContext<'_>,
    surface: &str,
    observed_readings: &[crate::morph::MorphAnalysis],
    target_gender: ObaObeGenderClass,
) -> Option<String> {
    let observed_cases = observed_readings
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    let mut readings_by_form = BTreeMap::<String, Vec<crate::morph::MorphAnalysis>>::new();

    for observed in observed_readings {
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if !is_oba_obe_numeral_analysis(&candidate)
                || !same_dictionary_ref(candidate.lemma_id.as_ref(), observed.lemma_id.as_ref())
                || !same_dictionary_ref(
                    candidate.paradigm_id.as_ref(),
                    observed.paradigm_id.as_ref(),
                )
                || lower_ru(&candidate.form) == lower_ru(surface)
            {
                continue;
            }
            readings_by_form
                .entry(lower_ru(&candidate.form))
                .or_default()
                .push(candidate);
        }
    }

    let mut candidates = BTreeSet::new();
    for readings in readings_by_form.values_mut() {
        if oba_obe_gender_class(readings) != Some(target_gender) {
            continue;
        }
        let candidate_cases = readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        if candidate_cases != observed_cases {
            continue;
        }
        if let Some(candidate) = readings.first() {
            candidates.insert(match_case(surface, &candidate.form));
        }
    }

    (candidates.len() == 1).then(|| candidates.into_iter().next()).flatten()
}
