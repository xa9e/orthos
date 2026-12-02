fn relative_pronoun_antecedent_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Vec<MorphosyntacticRelation<'a>> {
    let mut out = Vec::new();
    for relative_index in 0..tokens.len() {
        if tokens[relative_index].kind != TokenKind::Word {
            continue;
        }
        let relative_analyses = project_relative_pronoun_analyses(analyses_for_token(relative_index));
        if relative_analyses.is_empty() {
            continue;
        }
        let Some((antecedent_index, separator_start)) = relative_antecedent_index(
            tokens,
            relative_index,
            &relative_analyses,
            analyses_for_token,
        )
        else {
            continue;
        };
        if tokens[antecedent_index].kind != TokenKind::Word
            || gap_has_newline(tokens, antecedent_index, relative_index)
        {
            continue;
        }
        let antecedent_analyses = project_relative_antecedent_analyses(analyses_for_token(antecedent_index));
        if antecedent_analyses.is_empty() {
            continue;
        }
        if separator_start > antecedent_index + 1
            && tokens[antecedent_index + 1..separator_start]
                .iter()
                .any(|token| token.kind == TokenKind::Punctuation && token.text != ",")
        {
            continue;
        }

        let constraint = MorphosyntacticConstraint::Agreement(agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::RelativePronounAntecedent,
            &antecedent_analyses,
            &relative_analyses,
        ));
        out.push(morphosyntactic_relation(
            MorphosyntacticRelationKind::RelativePronounAntecedentAgreement,
            MorphosyntacticRole::Antecedent,
            antecedent_index,
            tokens[antecedent_index].clone(),
            antecedent_analyses,
            MorphosyntacticRole::RelativePronoun,
            relative_index,
            tokens[relative_index].clone(),
            relative_analyses,
            Span::new(tokens[antecedent_index].span.start, tokens[relative_index].span.end),
            SyntaxConfidence::Strong,
            Vec::new(),
            constraint,
        ));
    }
    out
}

fn project_relative_pronoun_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    let projected = analyses
        .into_iter()
        .filter(|analysis| analysis.lemma == "который" && analysis.pos.can_modify_noun())
        .collect::<Vec<_>>();
    if projected.is_empty() {
        return Vec::new();
    }
    projected
}

fn project_relative_antecedent_analyses(
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    reliable_noun_analyses(analyses)
}

fn relative_antecedent_index(
    tokens: &[Token<'_>],
    relative_index: usize,
    relative_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<(usize, usize)> {
    let previous = previous_non_whitespace_index(tokens, relative_index)?;
    if tokens[previous].kind == TokenKind::Punctuation && tokens[previous].text == "," {
        let (index, _) = resolve_relative_head_before(
            tokens,
            previous,
            relative_analyses,
            analyses_for_token,
        )?;
        return Some((index, previous));
    }
    if tokens[previous].kind == TokenKind::Word
        && (crate::morph::is_known_russian_preposition(tokens[previous].text)
            || analyses_for_token(previous)
                .iter()
                .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Preposition))
    {
        let before_preposition = previous_non_whitespace_index(tokens, previous)?;
        if tokens[before_preposition].kind == TokenKind::Punctuation
            && tokens[before_preposition].text == ","
        {
            let (index, _) = resolve_relative_head_before(
                tokens,
                before_preposition,
                relative_analyses,
                analyses_for_token,
            )?;
            return Some((index, before_preposition));
        }
        if recent_comma_before(tokens, before_preposition, 4).is_some() {
            return None;
        }
        let analyses = reliable_noun_analyses(analyses_for_token(before_preposition));
        return (!analyses.is_empty()).then_some((before_preposition, previous));
    }
    if tokens[previous].kind != TokenKind::Word
        || recent_comma_before(tokens, previous, 4).is_some()
    {
        return None;
    }
    let analyses = reliable_noun_analyses(analyses_for_token(previous));
    (!analyses.is_empty()).then_some((previous, relative_index))
}

/// A bounded agreement conflict that does not require selecting a unique
/// antecedent. Unlike a graph edge, it must not claim that either noun is
/// definitely the antecedent, or authorize a replacement of the pronoun.
pub(crate) fn local_prepositional_relative_alternatives_conflict<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    relative_index: usize,
) -> Option<(Span, DiagnosticProof)> {
    use crate::morph::{Case, Grammeme, Mood, PartOfSpeech};
    let relative = tokens.get(relative_index)?;
    if relative.kind != TokenKind::Word {
        return None;
    }
    let readings = |index| {
        crate::morph::prefer_project_analyses(
            ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index)).to_vec(),
        )
    };
    let relative_readings = readings(relative_index);
    if relative_readings.is_empty() || !relative_readings.iter().all(|a| {
        a.lemma == "который" && a.pos.can_modify_noun()
    }) {
        return None;
    }
    let (expected_case, _, _) = relative_pronoun_unique_preposition_government_case(tokens, relative_index)?;
    if !relative_readings.iter().any(|a| a.features.case == Some(expected_case)) {
        return None;
    }
    let preposition = previous_adjacent_word_index(tokens, relative_index)?;
    let comma = previous_non_whitespace_index(tokens, preposition)?;
    if tokens[comma].kind != TokenKind::Punctuation || tokens[comma].text != "," {
        return None;
    }
    let object = previous_non_whitespace_index(tokens, comma)?;
    let verb = previous_adjacent_word_index(tokens, object)?;
    let subject = previous_adjacent_word_index(tokens, verb)?;
    // Restrict this fallback to an entire simple SVO prefix. Unknown or
    // additional antecedents, coordination and fronting remain unresolved.
    if !is_sentence_initial(tokens, subject)
        || gap_has_newline(tokens, subject, relative_index)
    {
        return None;
    }
    let subjects = readings(subject);
    let objects = readings(object);
    let predicates = readings(verb);
    if subjects.is_empty() || objects.is_empty() || predicates.is_empty()
        || !subjects.iter().all(|a| a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Nominative))
        || !objects.iter().all(|a| a.pos == PartOfSpeech::Noun
            && matches!(a.features.case, Some(Case::Nominative | Case::Accusative)))
        || !objects.iter().any(|a| a.features.case == Some(Case::Accusative))
        || !predicates.iter().all(|a| {
            a.pos == PartOfSpeech::Verb
                && a.supports_subject_predicate_agreement()
                && a.features.mood != Some(Mood::Imperative)
                && a.has_grammeme(Grammeme::Transitive)
                && !a.has_grammeme(Grammeme::Intransitive)
                && !a.has_grammeme(Grammeme::Impersonal)
        })
        || agreement_check_for_analyses(crate::morph::AgreementRelationKind::SubjectPredicate, &subjects, &predicates).compatibility
            != crate::morph::MorphCompatibility::Compatible
    {
        return None;
    }
    let (body_predicate, _) = next_proven_predicate(tokens, ambiguity, relative_index, 6)?;
    if gap_has_newline(tokens, relative_index, body_predicate)
        || tokens[relative_index + 1..body_predicate].iter().any(|token| token.kind == TokenKind::Punctuation)
    {
        return None;
    }

    let span = Span::new(tokens[subject].span.start, relative.span.end);
    let mut proof = DiagnosticProof::new(DiagnosticProofKind::AgreementConflict, SyntaxConfidence::Strong)
        .with_fact(DiagnosticFact::new("relative_pronoun", relative.text, Some(relative.span)))
        .with_fact(DiagnosticFact::new("main_predicate", tokens[verb].text, Some(tokens[verb].span)))
        .with_fact(DiagnosticFact::new("relative_predicate", tokens[body_predicate].text, Some(tokens[body_predicate].span)));
    let mut expected = BTreeSet::new();
    let mut observed = BTreeSet::new();
    for (index, antecedents) in [(subject, &subjects), (object, &objects)] {
        let check = agreement_check_for_analyses(
            crate::morph::AgreementRelationKind::RelativePronounAntecedent,
            antecedents,
            &relative_readings,
        );
        if !check.is_confident_rejection() {
            return None;
        }
        let unification = check.unification.as_ref()?;
        proof = proof.with_fact(DiagnosticFact::new(
            "antecedent_alternative_conflict",
            format!("{}: {}", tokens[index].text, unification.summary()),
            Some(tokens[index].span),
        ));
        for conflict in &check.conflicts {
            expected.insert(format!("{}: {}", tokens[index].text, conflict.left));
            observed.insert(conflict.right.clone());
        }
    }
    if expected.is_empty() || observed.is_empty() {
        return None;
    }
    Some((span, proof.with_conflict(DiagnosticConflict {
        kind: "RelativePronounAntecedentAlternatives".to_owned(),
        expected: expected.into_iter().collect(),
        observed: observed.into_iter().collect(),
        span,
    })))
}
