/// Adds a conservative forward subject-predicate relation across exactly one
/// locally transparent word.  This is intentionally narrower than a generic
/// dependency search: the middle token must have only adverbial/particle-like
/// readings, and the right edge must already be a proven finite verb.
fn bounded_transparent_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for window_start in 0..tokens.len().saturating_sub(4) {
        let window = &tokens[window_start..window_start + 5];
        let [subject, first_gap, middle, second_gap, predicate] = window else {
            continue;
        };
        if subject.kind != TokenKind::Word
            || first_gap.kind != TokenKind::Whitespace
            || middle.kind != TokenKind::Word
            || second_gap.kind != TokenKind::Whitespace
            || predicate.kind != TokenKind::Word
            || !whitespace_blockers(first_gap.text).is_empty()
            || !whitespace_blockers(second_gap.text).is_empty()
        {
            continue;
        }
        let subject_index = window_start;
        let middle_index = window_start + 2;
        let predicate_index = window_start + 4;
        if !transparent_subject_predicate_middle(&analyses_for_token(middle_index)) {
            continue;
        }

        // Negation can follow the dependent of an earlier nominal head,
        // not just the subject itself. Resolve that attachment before
        // projecting the nearest noun to nominative.
        let recovered = if lower_ru(middle.text) == "не" {
            negated_genitive_subject_head(tokens, subject_index, predicate_index, analyses_for_token)
        } else {
            None
        };
        let (subject_index, subject_readings) = recovered.unwrap_or_else(|| {
            (subject_index, project_subject_analyses(subject, analyses_for_token(subject_index)))
        });
        let subject = &tokens[subject_index];
        let predicate_readings = proven_finite_predicate_readings(
            analyses_for_token(predicate_index),
            &subject_readings,
        );
        if predicate_readings.is_empty()
            || !readings_prove_nominative_subject(&subject_readings, &predicate_readings)
            || !adjacent_subject_context_is_safe(
                tokens,
                subject_index,
                predicate_index,
                &subject_readings,
                analyses_for_token,
            )
        {
            continue;
        }

        let candidate = SyntaxRelationCandidate {
            kind: SyntaxRelationKind::SubjectPredicate,
            left: subject.clone(),
            right: predicate.clone(),
            span: Span::new(subject.span.start, predicate.span.end),
            confidence: SyntaxConfidence::Strong,
            blockers: Vec::new(),
        };
        if let Some(relation) = build_subject_predicate_relation(
            &candidate,
            subject_index,
            subject.clone(),
            subject_readings,
            predicate_index,
            predicate.clone(),
            predicate_readings,
        ) {
            out.push(relation);
        }
    }
    out
}

fn transparent_subject_predicate_middle(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let analyses = crate::morph::prefer_project_analyses(analyses.to_vec());
    let has_adverbial_reading = analyses.iter().any(|analysis| {
        matches!(
            analysis.pos,
            crate::morph::PartOfSpeech::Adverb | crate::morph::PartOfSpeech::Particle
        )
    });
    has_adverbial_reading
        && analyses.iter().all(|analysis| match analysis.pos {
            crate::morph::PartOfSpeech::Adverb
            | crate::morph::PartOfSpeech::Particle
            | crate::morph::PartOfSpeech::Comparative
            | crate::morph::PartOfSpeech::Predicative => true,
            crate::morph::PartOfSpeech::Adjective => {
                analysis.features.adjective_form == Some(crate::morph::AdjectiveForm::Short)
            }
            crate::morph::PartOfSpeech::Noun
            | crate::morph::PartOfSpeech::Pronoun
            | crate::morph::PartOfSpeech::Numeral => !matches!(
                analysis.features.case,
                Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative) | None
            ),
            _ => false,
        })
}

fn proven_finite_predicate_readings(
    analyses: Vec<crate::morph::MorphAnalysis>,
    subject_analyses: &[crate::morph::MorphAnalysis],
) -> Vec<crate::morph::MorphAnalysis> {
    let analyses = project_finite_copula_over_byl_noun_homonym(analyses);
    if analyses.is_empty() {
        return Vec::new();
    }
    let finite = analyses
        .iter()
        .filter(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.supports_subject_predicate_agreement()
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
        .cloned()
        .collect::<Vec<_>>();
    if finite.is_empty() {
        return Vec::new();
    }
    let explicit_pronoun_subject = !subject_analyses.is_empty()
        && subject_analyses
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Pronoun);
    let only_contextually_safe_roles = analyses.iter().all(|analysis| {
        analysis.pos == crate::morph::PartOfSpeech::Particle
            || (explicit_pronoun_subject
                && predicate_homonym_is_safe_for_personal_subject(analysis))
            || (analysis.pos == crate::morph::PartOfSpeech::Verb
                && analysis.supports_subject_predicate_agreement()
                && analysis.features.mood != Some(crate::morph::Mood::Imperative))
    });
    if only_contextually_safe_roles {
        finite
    } else {
        Vec::new()
    }
}


fn predicate_homonym_is_safe_for_personal_subject(
    analysis: &crate::morph::MorphAnalysis,
) -> bool {
    if analysis.pos == crate::morph::PartOfSpeech::Conjunction
        && analysis.features.normalized_tags.contains("prnt")
    {
        return true;
    }
    if analysis.pos == crate::morph::PartOfSpeech::Verb
        && analysis.features.mood == Some(crate::morph::Mood::Imperative)
    {
        return true;
    }
    matches!(
        analysis.pos,
        crate::morph::PartOfSpeech::Noun
            | crate::morph::PartOfSpeech::Pronoun
            | crate::morph::PartOfSpeech::Numeral
    ) && !matches!(
        analysis.features.case,
        Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative) | None
    )
}
