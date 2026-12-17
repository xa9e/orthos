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

/// Rejection of one possible attachment, retaining its actual readings.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RelativeAntecedentConflict<'a> {
    pub term: MorphosyntacticTerm<'a>,
    pub unification: crate::morph::FeatureUnification,
}

/// Both local noun phrases disagree with the relative pronoun. There is
/// intentionally no selected head and no authority to suggest a replacement.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RelativeAlternativeConflict<'a> {
    /// Main-clause subject, then object. Neither is a preferred antecedent.
    pub alternatives: [RelativeAntecedentConflict<'a>; 2],
    pub main_predicate: MorphosyntacticTerm<'a>,
    pub preposition: crate::analysis::TokenIndex,
    pub expected_case: crate::morph::Case,
    pub relative_pronoun: MorphosyntacticTerm<'a>,
    pub relative_predicate: MorphosyntacticTerm<'a>,
    pub span: Span,
}

fn collect_relative_alternative_conflicts<'a>(
    facts: &LinguisticFactStore<'a>,
) -> Vec<RelativeAlternativeConflict<'a>> {
    // The store has already applied project preferences and disambiguation.
    // Read those slices directly, without cloning every word's morphology.
    let mut technical = None;
    facts.ambiguity().token_ambiguities().iter()
        .filter(|item| {
            item.token.kind == TokenKind::Word
                && !item.analyses.is_empty()
                && item.analyses.iter().all(is_relative_pronoun_reading)
        })
        .filter(|item| {
            // Even a blocked or compatible edge owns its attachment decision.
            !facts.agreement_graph().edges_for_token(item.token_index).any(|edge| {
                edge.kind == AgreementGraphEdgeKind::RelativePronounAntecedent
                    && edge.left.token_index == item.token_index
            })
        })
        .filter_map(|item| {
            local_prepositional_relative_conflict(facts.tokens(), facts.ambiguity(), item)
        })
        .filter(|conflict| {
            // Keep the detector and the document ledger on the same side
            // of opaque Markdown/code boundaries.
            !technical.get_or_insert_with(|| crate::technical::TechnicalSpanIndex::new(&facts.technical))
                .overlaps_opaque(conflict.span)
        })
        .collect()
}

fn local_prepositional_relative_conflict<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    relative: &TokenAmbiguity<'a>,
) -> Option<RelativeAlternativeConflict<'a>> {
    use crate::analysis::TokenIndex;
    use crate::morph::{AgreementRelationKind, Case, Grammeme, Mood, MorphCompatibility, PartOfSpeech};
    let relative_index = relative.token_index.get();
    let (expected_case, _, _) = relative_pronoun_unique_preposition_government_case(tokens, relative_index)?;
    if !relative.analyses.iter().any(|a| a.features.case == Some(expected_case)) {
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
    let readings = |index| ambiguity.analyses_for_token(TokenIndex::new(index));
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
        || crate::morph::agreement_reading_support(AgreementRelationKind::SubjectPredicate, subjects, predicates)
            .compatibility != MorphCompatibility::Compatible
    {
        return None;
    }
    let (body_predicate, body_readings) = next_proven_predicate(tokens, ambiguity, relative_index, 6)?;
    if gap_has_newline(tokens, relative_index, body_predicate)
        || tokens[relative_index + 1..body_predicate].iter().any(|token| token.kind == TokenKind::Punctuation)
    {
        return None;
    }

    let term = |index: usize, role, analyses| MorphosyntacticTerm {
        token_index: TokenIndex::new(index),
        token: tokens[index].clone(),
        role,
        analyses,
    };
    let reject = |index| {
        let antecedents = readings(index);
        let unification = crate::morph::relative_pronoun_antecedent_feature_unification(
            antecedents, &relative.analyses,
        );
        (unification.compatibility() == MorphCompatibility::Incompatible)
            .then(|| RelativeAntecedentConflict {
                term: term(index, MorphosyntacticRole::Antecedent, antecedents.to_vec()),
                unification,
            })
    };
    Some(RelativeAlternativeConflict {
        alternatives: [reject(subject)?, reject(object)?],
        main_predicate: term(verb, MorphosyntacticRole::Predicate, predicates.to_vec()),
        preposition: TokenIndex::new(preposition),
        expected_case,
        relative_pronoun: term(relative_index, MorphosyntacticRole::RelativePronoun, relative.analyses.clone()),
        relative_predicate: term(body_predicate, MorphosyntacticRole::Predicate, body_readings),
        span: Span::new(tokens[subject].span.start, relative.token.span.end),
    })
}
