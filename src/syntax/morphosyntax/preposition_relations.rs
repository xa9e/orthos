fn preposition_government_relations<'a>(
    tokens: &[Token<'a>],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
) -> Vec<MorphosyntacticRelation<'a>> {
    let all_candidates = preposition_governed_nominal_group_candidates(
        tokens,
        &preposition_registry.prepositions(),
        3,
    );
    let fixed_governors = all_candidates
        .iter()
        .filter(|candidate| candidate.group.modifiers.is_empty())
        .filter(|candidate| {
            preposition_registry.allows_fixed_surface(
                candidate.governor.text,
                candidate.group.head.token.text,
            )
        })
        .map(|candidate| candidate.governor_token)
        .collect::<BTreeSet<_>>();
    let candidates = all_candidates
        .into_iter()
        .filter(|candidate| !fixed_governors.contains(&candidate.governor_token))
        .filter(|candidate| !is_postposed_temporal_spustya(tokens, candidate.governor_token.get(), analyses_for_token))
        .filter(|candidate| {
            preposition_candidate_has_safe_roles(
                candidate,
                analyses_for_token,
                preposition_registry,
            )
        })
        .collect::<Vec<_>>();

    candidates
        .iter()
        .filter(|candidate| {
            !candidates.iter().any(|other| {
                other.governor_token == candidate.governor_token
                    && other.group.end_token() > candidate.group.end_token()
            })
        })
        .filter_map(|candidate| {
            let left_index = candidate.governor_token.get();
            let right_index = candidate.group.end_token();
            let left_analyses = analyses_for_token(left_index);
            let right_analyses = project_preposition_head_analyses(
                &candidate.group.head.token,
                analyses_for_token(right_index),
            );
            if right_analyses.is_empty() {
                return None;
            }
            let constraint = MorphosyntacticConstraint::Government(
                crate::morph::preposition_government_check(
                    preposition_registry,
                    candidate.governor.text,
                    &right_analyses,
                ),
            );
            Some(morphosyntactic_relation(
                MorphosyntacticRelationKind::PrepositionCaseGovernment,
                MorphosyntacticRole::CaseGovernor,
                left_index,
                candidate.governor.clone(),
                left_analyses,
                MorphosyntacticRole::GovernedNominal,
                right_index,
                candidate.group.head.token.clone(),
                right_analyses,
                candidate.span,
                candidate.confidence,
                candidate.blockers.clone(),
                constraint,
            ))
        })
        .collect()
}

fn preposition_candidate_has_safe_roles(
    candidate: &GovernedNominalGroupCandidate<'_>,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
) -> bool {
    if crate::morph::is_known_russian_preposition(candidate.group.head.token.text)
        || is_coordination_conjunction(candidate.group.head.token.text)
    {
        return false;
    }
    let head_analyses = project_preposition_head_analyses(
        &candidate.group.head.token,
        analyses_for_token(candidate.group.end_token()),
    );
    if head_analyses.is_empty() {
        return false;
    }
    let government_check = crate::morph::preposition_government_check(
        preposition_registry,
        candidate.governor.text,
        &head_analyses,
    );
    if government_check.compatibility == crate::morph::MorphCompatibility::Incompatible
        && preposition_head_has_unresolved_name_inflection(
            &candidate.group.head.token,
            &head_analyses,
        )
    {
        return false;
    }
    if !candidate.group.modifiers.is_empty()
        && head_analyses
            .iter()
            .all(|analysis| analysis.pos == crate::morph::PartOfSpeech::Pronoun)
    {
        return false;
    }

    candidate.group.modifiers.iter().all(|modifier| {
        if crate::morph::is_known_russian_preposition(modifier.token.text)
            || is_coordination_conjunction(modifier.token.text)
        {
            return false;
        }
        let analyses = analyses_for_token(modifier.token_index.get());
        // A cardinal quantifier governs its own nominal complement. The
        // outer preposition constrains the quantifier's case, not the
        // case of the counted noun ("через пять минут", not "минуты").
        // Leave the inner agreement/government to the quantity model.
        if analyses.iter().any(|analysis| {
            analysis.pos == crate::morph::PartOfSpeech::Numeral
                && analysis.features.case.is_some()
                && !matches!(
                    crate::morph::numeral_government_class(analysis),
                    crate::morph::NumeralGovernmentClass::One
                        | crate::morph::NumeralGovernmentClass::Ordinal
                )
        }) {
            return false;
        }
        let has_modifier = analyses.iter().any(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Adjective
                    | crate::morph::PartOfSpeech::Participle
                    | crate::morph::PartOfSpeech::Numeral
            )
        });
        let has_nominal_boundary = analyses.iter().any(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
            )
        });
        if !has_modifier {
            return false;
        }
        let agrees_with_head = analyses.iter().any(|modifier_analysis| {
            head_analyses.iter().any(|head_analysis| {
                crate::morph::adj_noun_agreement_check(
                    modifier_analysis,
                    head_analysis,
                )
                .compatibility
                    == crate::morph::MorphCompatibility::Compatible
            })
        });
        let has_participle = analyses
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Participle);
        let preposition_compatible_pronominals = analyses
            .iter()
            .filter(|analysis| {
                analysis.pos == crate::morph::PartOfSpeech::Adjective
                    && !analysis.features.normalized_tags.contains("anum")
                    && (analysis.features.normalized_tags.contains("apro")
                        || analysis.features.normalized_tags.contains("subx"))
            })
            .filter(|analysis| {
                analysis.features.case.is_some_and(|case| {
                    preposition_registry.allows_case(candidate.governor.text, case)
                        == crate::morph::MorphCompatibility::Compatible
                })
            })
            .collect::<Vec<_>>();
        let pronominal_continues_to_head = preposition_compatible_pronominals
            .iter()
            .any(|modifier_analysis| {
                head_analyses.iter().any(|head_analysis| {
                    nominal_modifier_features_are_compatible(
                        modifier_analysis,
                        head_analysis,
                    )
                })
            });
        if !preposition_compatible_pronominals.is_empty()
            && !pronominal_continues_to_head
        {
            return false;
        }
        !(has_nominal_boundary || has_participle) || agrees_with_head
    })
}

fn project_preposition_head_analyses(
    token: &Token<'_>,
    analyses: Vec<crate::morph::MorphAnalysis>,
) -> Vec<crate::morph::MorphAnalysis> {
    prefer_common_readings_for_lowercase(
        token,
        analyses
            .into_iter()
            .filter(|analysis| {
                analysis.features.case.is_some()
                    && matches!(
                        analysis.pos,
                        crate::morph::PartOfSpeech::Noun
                            | crate::morph::PartOfSpeech::Pronoun
                            | crate::morph::PartOfSpeech::Numeral
                            | crate::morph::PartOfSpeech::Adjective
                            | crate::morph::PartOfSpeech::Participle
                    )
            })
            .collect(),
    )
}

fn preposition_head_has_unresolved_name_inflection(
    token: &Token<'_>,
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    if crate::technical::is_intentional_mixed_script_compound(token.text)
        && analyses.iter().any(|analysis| {
            analysis.features.case.is_some()
                && matches!(
                    analysis.pos,
                    crate::morph::PartOfSpeech::Noun
                        | crate::morph::PartOfSpeech::Pronoun
                        | crate::morph::PartOfSpeech::Numeral
                )
        })
    {
        return false;
    }
    let starts_uppercase = token.text.chars().next().is_some_and(char::is_uppercase);
    let proper_name_only = !analyses.is_empty()
        && analyses.iter().all(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
        });
    starts_uppercase || proper_name_only
}

pub(crate) fn syntax_preposition_government_is_compatible(
    preposition: &str,
    nominal_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    crate::morph::preposition_government_check(
        &SYNTAX_PREPOSITION_GOVERNMENT,
        preposition,
        nominal_analyses,
    )
    .compatibility
        == crate::morph::MorphCompatibility::Compatible
}

/// `спустя` licenses a duration on its left as well as its right.
/// Protect only a dictionary-backed left duration; a bare preceding
/// non-temporal noun is not evidence of the postposition.
fn is_postposed_temporal_spustya(
    tokens: &[Token<'_>],
    index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    use crate::morph::{Case, Number, PartOfSpeech};
    if tokens.get(index).is_none_or(|token| lower_ru(token.text) != "спустя") {
        return false;
    }
    let Some(previous) = previous_adjacent_word_index(tokens, index) else {
        return false;
    };
    let readings = analyses_for_token(previous);
    let temporal = |a: &crate::morph::MorphAnalysis| {
        a.pos == PartOfSpeech::Noun && matches!(lower_ru(&a.lemma).as_str(),
            "секунда" | "минута" | "час" | "сутки" | "день" | "неделя" | "месяц" | "год" | "лето" | "десятилетие" | "век")
    };
    if readings.iter().any(|a| temporal(a) && a.features.case == Some(Case::Accusative)) {
        return true;
    }
    let Some(quantifier) = previous_adjacent_word_index(tokens, previous) else {
        return false;
    };
    readings.iter().any(|a| temporal(a) && a.features.case == Some(Case::Genitive))
        && analyses_for_token(quantifier).iter().any(|a| {
            a.pos == PartOfSpeech::Numeral && (a.features.case == Some(Case::Nominative)
                || a.features.case == Some(Case::Accusative)
                || (lower_ru(&a.lemma) == "несколько" && a.features.number != Some(Number::Singular)))
        })
}

pub(crate) fn syntax_preposition_rejects_case(preposition: &str, case: crate::morph::Case) -> bool {
    SYNTAX_PREPOSITION_GOVERNMENT.allows_case(preposition, case)
        == crate::morph::MorphCompatibility::Incompatible
}

/// Bounded evidence for a prepositional role despite nominal homonymy
/// (e.g. OpenCorpora's letter-name reading of "в").
fn preposition_has_local_nominal_complement(
    tokens: &[Token<'_>],
    index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(token) = tokens.get(index) else { return false; };
    if token.kind != TokenKind::Word
        || !crate::morph::is_known_russian_preposition(token.text)
        || !gap_blockers_after(tokens, index).is_empty()
    {
        return false;
    }
    let Some(next) = following_word_after_plain_gap(tokens, index) else { return false; };
    let readings = crate::morph::prefer_project_analyses(analyses_for_token(next));
    !readings.is_empty()
        && readings.iter().all(|a| matches!(a.pos, crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun))
        && syntax_preposition_government_is_compatible(token.text, &readings)
}
