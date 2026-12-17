include!("review.rs");

fn infer_relative_pronoun_clause_role(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    relative_index: usize,
    predicate_index: usize,
    predicate_analyses: &[crate::morph::MorphAnalysis],
) -> RelativePronounClauseRole {
    let readings = |index| ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
    if bounded_relative_predicate(tokens, relative_index, readings) != Some(predicate_index) {
        return RelativePronounClauseRole::Unresolved;
    }
    local_relative_pronoun_role(
        tokens,
        relative_index,
        predicate_index,
        predicate_analyses,
        readings,
        &SYNTAX_VERB_GOVERNMENT,
    )
}

/// Shared by pre-fact disambiguation and the clause model. Neither stage may
/// treat a merely possible accusative as proof of a direct object.
fn local_relative_pronoun_role<'a>(
    tokens: &[Token<'_>],
    relative_index: usize,
    predicate_index: usize,
    predicate_analyses: &[crate::morph::MorphAnalysis],
    readings: impl Fn(usize) -> &'a [crate::morph::MorphAnalysis],
    verbs: &crate::morph::VerbGovernmentRegistry,
) -> RelativePronounClauseRole {
    use crate::morph::{Case, PartOfSpeech};
    use RelativePronounClauseRole::{DirectObject, GovernedObject, Subject, Unresolved};

    // In "код которых инженер проверил" the noun owns the object
    // slot; the pronoun depends on the noun, not the verb. Even a
    // syncretic front is reason to abstain, never to force genitive.
    if fronted_relative_witness(tokens, relative_index, &readings).is_some() {
        return Unresolved;
    }
    if let Some(preposition) = previous_non_whitespace_index(tokens, relative_index)
        && tokens[preposition].kind == TokenKind::Word
        && (crate::morph::is_known_russian_preposition(tokens[preposition].text)
            || readings(preposition)
                .iter()
                .any(|a| a.pos == PartOfSpeech::Preposition))
    {
        return relative_prepositional_object_case(tokens, preposition, predicate_analyses, verbs)
            .map(RelativePronounClauseRole::PrepositionalObject)
            .unwrap_or(Unresolved);
    }

    let relative = readings(relative_index);
    let has_case = |case| {
        relative.iter().any(|analysis| {
            is_relative_pronoun_reading(analysis) && analysis.features.case == Some(case)
        })
    };
    // Unknown or unsupported material in a front is not a positive
    // witness. Still, it prevents proving the relative alone fills the slot.
    if has_case(Case::Genitive)
        && previous_adjacent_word_index(tokens, relative_index)
            .is_some_and(|index| recent_comma_before(tokens, index, 4).is_some())
    {
        return Unresolved;
    }
    let frame = relative_bare_frame(predicate_analyses, verbs);
    let subject = relative_clause_subject(
        tokens,
        relative_index,
        predicate_index,
        predicate_analyses,
        &readings,
        frame,
    );
    if subject == RelativeClauseSubject::Competing {
        return Unresolved;
    }
    if subject == RelativeClauseSubject::Overt {
        return match frame {
            RelativeBareFrame::Governed(case) => GovernedObject(case),
            RelativeBareFrame::Default
                if relative_predicate_is_reliable_transitive(predicate_analyses)
                    && !verb_is_immediately_negated(tokens, predicate_index) =>
            {
                DirectObject
            }
            _ => Unresolved,
        };
    }

    // Without a second subject, a reviewed frame can support an observed
    // oblique case but cannot license changing an arbitrary form into it.
    if !has_case(Case::Nominative) && frame != RelativeBareFrame::Default {
        return match frame {
            RelativeBareFrame::Governed(case) if has_case(case) => GovernedObject(case),
            _ => Unresolved,
        };
    }
    if adjacent_word_index(tokens, relative_index) == Some(predicate_index)
        && relative_subject_predicate_is_reliable(predicate_analyses)
    {
        return Subject;
    }
    Unresolved
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RelativeBareFrame {
    /// No reviewed alternative to ordinary transitive accusative.
    Default,
    Governed(crate::morph::Case),
    Ambiguous,
}

/// If even one reading licenses a non-accusative case, transitivity is
/// insufficient. All verb readings must agree on a unique alternative.
fn relative_bare_frame(
    predicate_analyses: &[crate::morph::MorphAnalysis],
    verbs: &crate::morph::VerbGovernmentRegistry,
) -> RelativeBareFrame {
    use crate::morph::{Case, PartOfSpeech};
    let mut cases = BTreeSet::new();
    let mut complete = true;
    for predicate in predicate_analyses
        .iter()
        .filter(|a| a.pos == PartOfSpeech::Verb)
    {
        let allowed = verbs.direct_cases_for_lemma(&predicate.lemma);
        complete &= !allowed.is_empty();
        cases.extend(allowed);
    }
    if cases.iter().all(|case| *case == Case::Accusative) {
        RelativeBareFrame::Default
    } else if complete && cases.len() == 1 {
        RelativeBareFrame::Governed(*cases.first().unwrap())
    } else {
        RelativeBareFrame::Ambiguous
    }
}

fn relative_prepositional_object_case(
    tokens: &[Token<'_>],
    preposition_index: usize,
    predicate_analyses: &[crate::morph::MorphAnalysis],
    verbs: &crate::morph::VerbGovernmentRegistry,
) -> Option<crate::morph::Case> {
    let preposition = lower_ru(tokens[preposition_index].text);
    let lemmas = predicate_analyses
        .iter()
        .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Verb)
        .map(|analysis| lower_ru(&analysis.lemma))
        .collect::<BTreeSet<_>>();
    if lemmas.is_empty() {
        return None;
    }
    let mut cases = BTreeSet::new();
    for lemma in lemmas {
        let entries = verbs
            .prepositional_entries_for_lemma(&lemma)
            .into_iter()
            .filter(|entry| entry.preposition.as_deref() == Some(preposition.as_str()))
            .collect::<Vec<_>>();
        if entries.is_empty() {
            return None;
        }
        for entry in entries {
            cases.extend(entry.allowed_cases.iter().copied());
        }
    }
    (cases.len() == 1).then(|| *cases.iter().next().unwrap())
}

pub(crate) fn relative_pronoun_unique_preposition_government_case(
    tokens: &[Token<'_>],
    relative_index: usize,
) -> Option<(crate::morph::Case, Span, String)> {
    let preposition_index = previous_non_whitespace_index(tokens, relative_index)?;
    let preposition_token = tokens.get(preposition_index)?;
    if preposition_token.kind != TokenKind::Word {
        return None;
    }
    let entries = SYNTAX_PREPOSITION_GOVERNMENT.lookup(preposition_token.text);
    if entries.is_empty() {
        return None;
    }
    let cases = entries
        .iter()
        .flat_map(|entry| entry.allowed_cases.iter().copied())
        .collect::<BTreeSet<_>>();
    if cases.len() != 1 {
        return None;
    }
    Some((
        *cases.iter().next().unwrap(),
        preposition_token.span,
        lower_ru(preposition_token.text),
    ))
}

fn relative_role_boundary(token: &Token<'_>) -> bool {
    match token.kind {
        TokenKind::Whitespace => !disambiguation_whitespace_is_local(token),
        TokenKind::Word | TokenKind::Number => false,
        TokenKind::Punctuation | TokenKind::Other => true,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RelativeClauseSubject {
    Absent,
    Competing,
    Overt,
}

fn relative_clause_subject<'a>(
    tokens: &[Token<'_>],
    relative_index: usize,
    predicate_index: usize,
    predicate_analyses: &[crate::morph::MorphAnalysis],
    readings: impl Fn(usize) -> &'a [crate::morph::MorphAnalysis],
    frame: RelativeBareFrame,
) -> RelativeClauseSubject {
    use crate::morph::{Case, MorphCompatibility};
    let relative_can_be_subject = readings(relative_index).iter().any(|a| {
        is_relative_pronoun_reading(a)
            && a.features.case == Some(Case::Nominative)
            && predicate_analyses
                .iter()
                .any(|p| relative_subject_predicate_features_are_compatible(a, p))
    });
    let mut evidence = RelativeClauseSubject::Absent;
    let end = (predicate_index + 6).min(tokens.len());
    for (index, token) in tokens.iter().enumerate().take(end).skip(relative_index + 1) {
        if relative_role_boundary(token) {
            break;
        }
        if index == predicate_index || token.kind != TokenKind::Word {
            continue;
        }
        let candidate = readings(index);
        if !candidate.iter().any(|a| {
            a.features.case == Some(Case::Nominative)
                && predicate_analyses.iter().any(|p| {
                    crate::morph::subject_predicate_compatibility(a, p)
                        == MorphCompatibility::Compatible
                })
        }) {
            continue;
        }
        // In "студенты, которые читают книги", книги can itself be the
        // object. Its nominative homonym must not force "которых".
        if relative_can_be_subject
            && candidate.iter().any(|a| match frame {
                RelativeBareFrame::Default => a.features.case == Some(Case::Accusative),
                RelativeBareFrame::Governed(case) => a.features.case == Some(case),
                RelativeBareFrame::Ambiguous => a.features.case != Some(Case::Nominative),
            })
        {
            evidence = RelativeClauseSubject::Competing;
            continue;
        }
        return RelativeClauseSubject::Overt;
    }
    evidence
}
