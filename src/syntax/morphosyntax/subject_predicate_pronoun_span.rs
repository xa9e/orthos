const PERSONAL_SUBJECT_MAX_INTERVENING_WORDS: usize = 4;

fn bounded_personal_pronoun_subject_predicate_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for subject_index in 0..tokens.len() {
        let subject = &tokens[subject_index];
        if subject.kind != TokenKind::Word {
            continue;
        }
        let subject_readings = project_subject_analyses(
            subject,
            analyses_for_token(subject_index),
        );
        if !readings_prove_explicit_personal_subject(&subject_readings) {
            continue;
        }

        let mut crossed_words = 0usize;
        let mut previous_word_index = subject_index;
        for predicate_index in subject_index + 1..tokens.len() {
            let token = &tokens[predicate_index];
            match token.kind {
                TokenKind::Whitespace => {
                    if !whitespace_blockers(token.text).is_empty() {
                        break;
                    }
                    continue;
                }
                TokenKind::Punctuation | TokenKind::Other => break,
                TokenKind::Number => {
                    if crossed_words >= PERSONAL_SUBJECT_MAX_INTERVENING_WORDS {
                        break;
                    }
                    crossed_words += 1;
                    continue;
                }
                TokenKind::Word => {}
            }

            let readings = analyses_for_token(predicate_index);
            let predicate_readings = proven_finite_predicate_readings(
                readings.clone(),
                &subject_readings,
            );
            if !predicate_readings.is_empty() {
                if particle_homonym_precedes_later_predicate(
                    tokens,
                    predicate_index,
                    &readings,
                    analyses_for_token,
                ) {
                    if crossed_words >= PERSONAL_SUBJECT_MAX_INTERVENING_WORDS {
                        break;
                    }
                    crossed_words += 1;
                    previous_word_index = predicate_index;
                    continue;
                }
                if personal_subject_outer_context_is_safe(
                    tokens,
                    subject_index,
                    predicate_index,
                    analyses_for_token,
                ) {
                    let candidate = SyntaxRelationCandidate {
                        kind: SyntaxRelationKind::SubjectPredicate,
                        left: subject.clone(),
                        right: token.clone(),
                        span: Span::new(subject.span.start, token.span.end),
                        confidence: SyntaxConfidence::Strong,
                        blockers: Vec::new(),
                    };
                    if let Some(relation) = build_subject_predicate_relation(
                        &candidate,
                        subject_index,
                        subject.clone(),
                        subject_readings.clone(),
                        predicate_index,
                        token.clone(),
                        predicate_readings,
                    ) {
                        out.push(relation);
                    }
                }
                break;
            }

            if crossed_words >= PERSONAL_SUBJECT_MAX_INTERVENING_WORDS
                || !personal_subject_intervening_word_is_safe(
                    tokens,
                    previous_word_index,
                    predicate_index,
                    &readings,
                )
            {
                break;
            }
            crossed_words += 1;
            previous_word_index = predicate_index;
        }
    }
    out
}

fn particle_homonym_precedes_later_predicate(
    tokens: &[Token<'_>],
    word_index: usize,
    analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if !analyses
        .iter()
        .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Particle)
    {
        return false;
    }

    let mut crossed_words = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(word_index + 1) {
        match token.kind {
            TokenKind::Whitespace => {
                if !whitespace_blockers(token.text).is_empty() {
                    return false;
                }
            }
            TokenKind::Punctuation | TokenKind::Other | TokenKind::Number => return false,
            TokenKind::Word => {
                let readings = crate::morph::prefer_project_analyses(analyses_for_token(index));
                if !readings.is_empty()
                    && readings.iter().all(|analysis| {
                        is_predicate_analysis(analysis)
                            && analysis.features.mood != Some(crate::morph::Mood::Imperative)
                    })
                {
                    return true;
                }
                if crossed_words >= 1
                    || !transparent_subject_predicate_middle(&readings)
                {
                    return false;
                }
                crossed_words += 1;
            }
        }
    }
    false
}

fn readings_prove_explicit_personal_subject(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Pronoun
                && analysis.features.case == Some(crate::morph::Case::Nominative)
                && analysis.features.person.is_some()
                && analysis.features.number.is_some()
        })
}

/// The second half of a fixed modal particle is not the surname Ли.
/// Keep the title-case name available, even after «едва».
pub(crate) fn modal_li_at(tokens: &[Token<'_>], index: usize) -> bool {
    index >= 2
        && matches!(tokens[index].text, "ли" | "ЛИ")
        && tokens[index - 1].kind == TokenKind::Whitespace
        && !tokens[index - 1].text.contains(['\n', '\r'])
        && tokens[index - 2].kind == TokenKind::Word
        && matches!(lower_ru(tokens[index - 2].text).as_str(), "вряд" | "навряд" | "едва")
}

fn personal_subject_intervening_word_is_safe(
    tokens: &[Token<'_>],
    previous_word_index: usize,
    word_index: usize,
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    // Let «ты» control the predicate across «вряд ли», including
    // when the verb really is wrong: «ты вряд ли успеете».
    if modal_li_at(tokens, word_index) {
        return true;
    }
    let token = &tokens[word_index];
    let lower = lower_ru(token.text);
    if is_coordination_conjunction(token.text)
        || matches!(
            lower.as_str(),
            "что" | "чтобы" | "если" | "когда" | "пока" | "поскольку" | "хотя"
                | "словно" | "будто" | "который" | "которая" | "которое" | "которые"
        )
    {
        return false;
    }
    if crate::morph::is_known_russian_preposition(token.text) {
        return true;
    }
    let analyses = crate::morph::prefer_project_analyses(analyses.to_vec());
    if analyses.is_empty() || analyses.iter().any(is_predicate_analysis) {
        return false;
    }

    let nominal = analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            )
        })
        .collect::<Vec<_>>();
    if !nominal.is_empty()
        && nominal
            .iter()
            .all(|analysis| analysis.features.case == Some(crate::morph::Case::Nominative))
    {
        return false;
    }
    let capitalized_proper_nominative = nominal.iter().any(|analysis| {
        analysis.features.case == Some(crate::morph::Case::Nominative)
            && analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
    });
    if capitalized_proper_nominative
        && !crate::morph::is_known_russian_preposition(tokens[previous_word_index].text)
    {
        return false;
    }
    true
}


fn personal_subject_outer_context_is_safe(
    tokens: &[Token<'_>],
    subject_index: usize,
    predicate_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    if subject_candidate_is_final_member_of_nominal_list(
        tokens,
        subject_index,
        predicate_index,
        analyses_for_token,
    ) || subject_is_head_of_prepositional_nominal_group(
        tokens,
        subject_index,
        analyses_for_token,
    ) {
        return false;
    }
    let Some(previous_index) = previous_non_space_token(tokens, subject_index) else {
        return true;
    };
    if tokens[previous_index].kind != TokenKind::Word {
        return true;
    }
    if crate::morph::is_known_russian_preposition(tokens[previous_index].text) {
        return false;
    }
    !is_coordination_conjunction(tokens[previous_index].text)
        || is_sentence_initial(tokens, previous_index)
        || subject_follows_initial_da_i_prefix(tokens, previous_index, subject_index)
}
