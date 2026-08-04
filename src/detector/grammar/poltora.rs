#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum PoltoraGenderClass {
    Feminine,
    MasculineOrNeuter,
}

impl PoltoraGenderClass {
    fn label(self) -> &'static str {
        match self {
            Self::Feminine => "Feminine",
            Self::MasculineOrNeuter => "MasculineOrNeuter",
        }
    }
}

#[derive(Debug, Clone)]
struct PoltoraNounTarget {
    gender: PoltoraGenderClass,
    form: String,
    lemma: String,
    lemma_id: Option<crate::morph::LemmaId>,
    paradigm_id: Option<crate::morph::ParadigmId>,
}

fn poltora_agreement_basic_detector(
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
            || !numeral_readings.iter().all(is_direct_poltora_analysis)
        {
            continue;
        }
        let noun_readings = ctx
            .morph
            .analyze(noun.text)
            .into_iter()
            .filter(|analysis| analysis.pos == PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        let Some(target) = unique_poltora_noun_target(ctx, &noun_readings) else {
            continue;
        };
        let Some(observed_numeral_gender) = poltora_gender_class(&numeral_readings) else {
            continue;
        };

        let noun_form_is_valid = lower_ru(noun.text) == lower_ru(&target.form);
        let numeral_gender_is_valid = observed_numeral_gender == target.gender;
        if noun_form_is_valid && numeral_gender_is_valid {
            continue;
        }

        let target_numeral = if numeral_gender_is_valid {
            Some(numeral.text.to_string())
        } else {
            poltora_counterpart_replacement(
                ctx,
                numeral.text,
                &numeral_readings,
                target.gender,
            )
        };
        let replacement = target_numeral.map(|target_numeral| {
            format!(
                "{}{}{}",
                target_numeral,
                gap.text,
                match_case(noun.text, &target.form)
            )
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
            "noun_lemma",
            &target.lemma,
            Some(noun.span),
        ))
        .with_fact(crate::syntax::DiagnosticFact::new(
            "target_noun_form",
            &target.form,
            Some(noun.span),
        ))
        .with_conflict(crate::syntax::DiagnosticConflict {
            kind: "PoltoraGenderCountAgreement".to_string(),
            expected: vec![target.gender.label().to_string(), "Genitive".to_string(), "Singular".to_string()],
            observed: poltora_observed_signature(
                observed_numeral_gender,
                &noun_readings,
            ),
            span,
        });
        let mut issue = mk_issue(rule, ctx, span, message.to_owned(), replacement);
        issue.proof = Some(proof);
        out.push(issue);
    }

    out.extend(poltora_oblique_agreement_issues(rule, ctx, message));
    Ok(out)
}

fn is_direct_poltora_analysis(analysis: &crate::morph::MorphAnalysis) -> bool {
    analysis.pos == PartOfSpeech::Numeral
        && lower_ru(&analysis.lemma) == "полтора"
        && analysis.features.gender.is_some()
        && matches!(
            analysis.features.case,
            Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
        )
}

fn poltora_gender_class(
    analyses: &[crate::morph::MorphAnalysis],
) -> Option<PoltoraGenderClass> {
    let mut class = None;
    for analysis in analyses {
        let current = match analysis.features.gender? {
            crate::morph::Gender::Feminine => PoltoraGenderClass::Feminine,
            crate::morph::Gender::Masculine | crate::morph::Gender::Neuter => {
                PoltoraGenderClass::MasculineOrNeuter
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

fn unique_poltora_noun_target(
    ctx: &DetectorContext<'_>,
    noun_readings: &[crate::morph::MorphAnalysis],
) -> Option<PoltoraNounTarget> {
    let mut targets = BTreeMap::<
        (String, Option<crate::morph::LemmaId>, Option<crate::morph::ParadigmId>),
        PoltoraNounTarget,
    >::new();

    for observed in noun_readings.iter().filter(|analysis| {
        !analysis.features.normalized_tags.contains("pltm")
            && matches!(
                analysis.features.gender,
                Some(
                    crate::morph::Gender::Masculine
                        | crate::morph::Gender::Feminine
                        | crate::morph::Gender::Neuter
                )
            )
    }) {
        let gender = poltora_gender_class(std::slice::from_ref(observed))?;
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if candidate.pos != PartOfSpeech::Noun
                || candidate.features.case != Some(crate::morph::Case::Genitive)
                || candidate.features.number != Some(crate::morph::Number::Singular)
                || candidate.features.gender != observed.features.gender
                || candidate.features.normalized_tags.contains("pltm")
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
            targets.entry(key).or_insert_with(|| PoltoraNounTarget {
                gender,
                form: candidate.form.clone(),
                lemma: candidate.lemma.clone(),
                lemma_id: candidate.lemma_id.clone(),
                paradigm_id: candidate.paradigm_id.clone(),
            });
        }
    }

    if targets.len() != 1 {
        return None;
    }
    let target = targets.into_values().next()?;
    noun_readings.iter().any(|analysis| {
        analysis.lemma == target.lemma
            && same_dictionary_ref(analysis.lemma_id.as_ref(), target.lemma_id.as_ref())
            && same_dictionary_ref(analysis.paradigm_id.as_ref(), target.paradigm_id.as_ref())
    }).then_some(target)
}

fn poltora_counterpart_replacement(
    ctx: &DetectorContext<'_>,
    surface: &str,
    observed_readings: &[crate::morph::MorphAnalysis],
    target_gender: PoltoraGenderClass,
) -> Option<String> {
    let observed_cases = observed_readings
        .iter()
        .filter_map(|analysis| analysis.features.case)
        .collect::<BTreeSet<_>>();
    let mut forms = BTreeMap::<String, Vec<crate::morph::MorphAnalysis>>::new();

    for observed in observed_readings {
        for candidate in ctx.morph.analyses_for_lemma(&observed.lemma) {
            if !is_direct_poltora_analysis(&candidate)
                || !same_dictionary_ref(candidate.lemma_id.as_ref(), observed.lemma_id.as_ref())
                || !same_dictionary_ref(
                    candidate.paradigm_id.as_ref(),
                    observed.paradigm_id.as_ref(),
                )
                || lower_ru(&candidate.form) == lower_ru(surface)
            {
                continue;
            }
            forms.entry(lower_ru(&candidate.form)).or_default().push(candidate);
        }
    }

    let mut candidates = BTreeSet::new();
    for readings in forms.values() {
        if poltora_gender_class(readings) != Some(target_gender) {
            continue;
        }
        let cases = readings
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        if cases == observed_cases
            && let Some(candidate) = readings.first()
        {
            candidates.insert(match_case(surface, &candidate.form));
        }
    }
    (candidates.len() == 1).then(|| candidates.into_iter().next()).flatten()
}

fn poltora_observed_signature(
    numeral_gender: PoltoraGenderClass,
    noun_readings: &[crate::morph::MorphAnalysis],
) -> Vec<String> {
    let mut observed = BTreeSet::from([numeral_gender.label().to_string()]);
    for analysis in noun_readings {
        if let Some(case) = analysis.features.case {
            observed.insert(format!("{case:?}"));
        }
        if let Some(number) = analysis.features.number {
            observed.insert(format!("{number:?}"));
        }
    }
    observed.into_iter().collect()
}
