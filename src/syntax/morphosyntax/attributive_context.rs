fn attributive_context_is_safe(
    tokens: &[Token<'_>],
    modifier_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(previous_index) = previous_non_space_token(tokens, modifier_index) else {
        return true;
    };
    let previous = &tokens[previous_index];
    if previous.kind == TokenKind::Number {
        return false;
    }
    if previous.kind != TokenKind::Word {
        return !matches!(previous.text, "," | ";" | ":" | "—" | "–");
    }
    if is_coordination_conjunction(previous.text)
        || analyses_for_token(previous_index)
            .iter()
            .any(|analysis| analysis.pos == crate::morph::PartOfSpeech::Numeral)
    {
        return false;
    }

    !attributive_modifier_agrees_with_nominal(
        &analyses_for_token(modifier_index),
        &analyses_for_token(previous_index),
    )
}

fn attributive_relation_has_competing_right_head(
    tokens: &[Token<'_>],
    adjacent_head_index: usize,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    _adjacent_head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let Some(later_index) = following_word_after_plain_gap(tokens, adjacent_head_index) else {
        return false;
    };
    let later = analyses_for_token(later_index);
    if attributive_modifier_agrees_with_nominal(modifier_analyses, &later) {
        return true;
    }
    if later.iter().any(analysis_can_be_attributive_modifier) {
        let Some(final_head_index) = following_word_after_plain_gap(tokens, later_index) else {
            return false;
        };
        return attributive_modifier_agrees_with_nominal(
            modifier_analyses,
            &analyses_for_token(final_head_index),
        );
    }
    false
}

fn attributive_relation_has_unresolved_proper_name_inflection(
    head: &Token<'_>,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let head_is_proper_oblique_singular = head.text.chars().next().is_some_and(char::is_uppercase)
        && !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis
                .features
                .grammemes
                .contains(&crate::morph::Grammeme::ProperName)
                && analysis.features.number == Some(crate::morph::Number::Singular)
                && matches!(
                    analysis.features.case,
                    Some(
                        crate::morph::Case::Genitive
                            | crate::morph::Case::Dative
                            | crate::morph::Case::Instrumental
                            | crate::morph::Case::Prepositional
                            | crate::morph::Case::Locative
                            | crate::morph::Case::Partitive
                    )
                )
        });
    let modifier_can_be_direct_plural = modifier_analyses.iter().any(|analysis| {
        analysis.features.number == Some(crate::morph::Number::Plural)
            && matches!(
                analysis.features.case,
                Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
            )
    });
    head_is_proper_oblique_singular && modifier_can_be_direct_plural
}

fn attributive_relation_has_competing_nonmodifier_role(
    tokens: &[Token<'_>],
    modifier_index: usize,
    head_index: usize,
    modifier: &Token<'_>,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let agreement = crate::morph::agreement_reading_support(
        crate::morph::AgreementRelationKind::AdjectiveNoun,
        modifier_analyses,
        head_analyses,
    );
    if agreement.compatibility != crate::morph::MorphCompatibility::Incompatible {
        return false;
    }

    modifier_readings_are_substantivized(modifier_analyses)
        || has_nested_genitive_reading(
            tokens, modifier_index, head_index, modifier_analyses, head_analyses, analyses_for_token,
        )
        || pronominal_plural_can_stand_before_proper_name(
            modifier_analyses,
            head_analyses,
        )
        || attributive_relation_is_predicative_instrumental(
            tokens,
            modifier_index,
            head_index,
            modifier_analyses,
            head_analyses,
            analyses_for_token,
        )
        || capitalized_adjective_can_be_object_before_postposed_subject(
            tokens,
            modifier_index,
            modifier,
            modifier_analyses,
            head_analyses,
            analyses_for_token,
        )
}

/// A genitive can depend on a substantivized plural adjective, even when
/// OpenCorpora lacks Subx (пример [переменных [окружения]]). Do not promote
/// the last word's direct plural homonym to the head of a confidently
/// *wrong* adjective phrase. This only blocks an already refuted attachment;
/// an agreeing reading, even an ambiguous one, is left intact.
fn has_nested_genitive_reading(
    tokens: &[Token<'_>],
    modifier: usize,
    head: usize,
    modifiers: &[crate::morph::MorphAnalysis],
    heads: &[crate::morph::MorphAnalysis],
    readings: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    use crate::morph::{Case, Grammeme, Number, PartOfSpeech};
    if !modifiers.iter().any(|a| {
        a.pos == PartOfSpeech::Adjective
            && a.features.number == Some(Number::Plural)
            && a.features.case == Some(Case::Genitive)
            && a.features.normalized_tags.contains("qual")
            && !a.features.normalized_tags.contains("apro")
    }) {
        return false;
    }
    let Some(governor) = previous_adjacent_word_index(tokens, modifier) else {
        return false;
    };
    if following_word_after_plain_gap(tokens, modifier) != Some(head)
        || gap_has_newline(tokens, governor, head)
        || !gap_blockers_after(tokens, governor).is_empty()
        || !gap_blockers_after(tokens, modifier).is_empty()
    {
        return false;
    }
    let syncretic = heads.iter().any(|a| {
        a.pos == PartOfSpeech::Noun
            && !a.has_grammeme(Grammeme::ProperName)
            && a.features.case == Some(Case::Genitive)
            && a.features.number == Some(Number::Singular)
            && heads.iter().any(|b| {
                b.pos == PartOfSpeech::Noun
                    && b.lemma == a.lemma
                    && b.features.number == Some(Number::Plural)
                    && matches!(b.features.case, Some(Case::Nominative | Case::Accusative))
            })
    });
    syncretic && readings(governor).iter().any(|a| {
        a.pos == PartOfSpeech::Noun
            && !a.has_grammeme(Grammeme::ProperName)
            && matches!(a.features.case, Some(Case::Nominative | Case::Accusative))
    })
}

fn modifier_readings_are_substantivized(
    analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    !analyses.is_empty()
        && analyses
            .iter()
            .all(|analysis| analysis.features.normalized_tags.contains("subx"))
}

fn pronominal_plural_can_stand_before_proper_name(
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
) -> bool {
    let modifier_is_direct_plural_pronominal = modifier_analyses.iter().any(|analysis| {
        analysis.features.normalized_tags.contains("apro")
            && analysis.features.number == Some(crate::morph::Number::Plural)
            && matches!(
                analysis.features.case,
                Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
            )
    });
    let head_is_singular_proper_name = !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis.features.number == Some(crate::morph::Number::Singular)
                && analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::ProperName)
        });
    modifier_is_direct_plural_pronominal && head_is_singular_proper_name
}

fn attributive_relation_is_predicative_instrumental(
    tokens: &[Token<'_>],
    modifier_index: usize,
    head_index: usize,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let modifier_has_instrumental = modifier_analyses.iter().any(|analysis| {
        analysis.features.case == Some(crate::morph::Case::Instrumental)
    });
    let head_is_nominative = !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        });
    if !modifier_has_instrumental || !head_is_nominative {
        return false;
    }

    let predicate_before = previous_word_token(tokens, modifier_index)
        .is_some_and(|predicate_index| {
            readings_prove_predicate_role(&analyses_for_token(predicate_index))
        });
    let predicate_after = following_word_after_plain_gap(tokens, head_index)
        .is_some_and(|predicate_index| {
            readings_prove_predicate_role(&analyses_for_token(predicate_index))
        });
    predicate_before || predicate_after
}

fn capitalized_adjective_can_be_object_before_postposed_subject(
    tokens: &[Token<'_>],
    modifier_index: usize,
    modifier: &Token<'_>,
    modifier_analyses: &[crate::morph::MorphAnalysis],
    head_analyses: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let modifier_is_capitalized_accusative = modifier
        .text
        .chars()
        .next()
        .is_some_and(char::is_uppercase)
        && modifier_analyses.iter().any(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Accusative)
        });
    let head_is_nominative = !head_analyses.is_empty()
        && head_analyses.iter().all(|analysis| {
            analysis.features.case == Some(crate::morph::Case::Nominative)
        });
    if !modifier_is_capitalized_accusative || !head_is_nominative {
        return false;
    }

    previous_word_token(tokens, modifier_index).is_some_and(|predicate_index| {
        let predicate_analyses = analyses_for_token(predicate_index);
        readings_prove_predicate_role(&predicate_analyses)
            && predicate_analyses.iter().any(|analysis| {
                analysis
                    .features
                    .grammemes
                    .contains(&crate::morph::Grammeme::Transitive)
            })
    })
}


fn attributive_relation_is_preposition_locked(
    tokens: &[Token<'_>],
    modifier_index: usize,
) -> bool {
    let Some(previous_index) = previous_word_token(tokens, modifier_index) else {
        return false;
    };
    only_whitespace_between(tokens, previous_index, modifier_index)
        && crate::morph::is_known_russian_preposition(tokens[previous_index].text)
}


fn attributive_pronominal_modifier_is_postpredicate_locked(
    tokens: &[Token<'_>],
    modifier_index: usize,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    let modifier_analyses = analyses_for_token(modifier_index);
    let has_pronominal_modifier = modifier_analyses.iter().any(|analysis| {
        analysis_can_be_attributive_modifier(analysis)
            && analysis.features.normalized_tags.contains("apro")
    });
    let has_competing_nonmodifier = modifier_analyses
        .iter()
        .any(|analysis| !analysis_can_be_attributive_modifier(analysis));
    if !has_pronominal_modifier || !has_competing_nonmodifier {
        return false;
    }

    let Some(previous_index) = previous_non_space_token(tokens, modifier_index) else {
        return false;
    };
    if tokens[previous_index].kind != TokenKind::Word {
        return false;
    }
    if readings_prove_predicate_role(&analyses_for_token(previous_index)) {
        return true;
    }
    if !matches!(lower_ru(tokens[previous_index].text).as_str(), "же" | "ли" | "бы" | "б") {
        return false;
    }
    let Some(predicate_index) = previous_non_space_token(tokens, previous_index) else {
        return false;
    };
    tokens[predicate_index].kind == TokenKind::Word
        && readings_prove_predicate_role(&analyses_for_token(predicate_index))
}

/// A fixed prepositional complement has an independent interpretation.
/// Do not force it into the attributive slot of a following noun.
pub(crate) fn modifier_is_fixed_prepositional_complement(
    tokens: &[Token<'_>],
    modifier: usize,
    registry: &crate::morph::PrepositionGovernmentRegistry,
) -> bool {
    previous_adjacent_word_index(tokens, modifier).is_some_and(|previous| {
        registry.allows_fixed_surface(tokens[previous].text, tokens[modifier].text)
    })
}

pub(crate) fn syntax_modifier_is_fixed_prepositional_complement(
    tokens: &[Token<'_>],
    modifier: usize,
) -> bool {
    modifier_is_fixed_prepositional_complement(tokens, modifier, &SYNTAX_PREPOSITION_GOVERNMENT)
}

/// A preposition can license a noun reading of an apparent modifier.
/// In "для данных времени" both "данных" and "времени" are nominal;
/// prepositional context alone cannot prove an adjective/head conflict.
fn prepositional_modifier_has_genitive_attachment_alternative(
    tokens: &[Token<'_>],
    modifier: usize,
    head: usize,
    modifiers: &[crate::morph::MorphAnalysis],
    heads: &[crate::morph::MorphAnalysis],
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    registry: &crate::morph::PrepositionGovernmentRegistry,
) -> bool {
    use crate::morph::{Case, Grammeme, MorphCompatibility, PartOfSpeech};
    if agreement_check_for_analyses(
        crate::morph::AgreementRelationKind::AdjectiveNoun, modifiers, heads,
    ).compatibility != MorphCompatibility::Incompatible {
        return false;
    }
    let Some(preposition) = previous_adjacent_word_index(tokens, modifier) else {
        return false;
    };
    if following_word_after_plain_gap(tokens, modifier) != Some(head)
        || !gap_blockers_after(tokens, preposition).is_empty()
        || !gap_blockers_after(tokens, modifier).is_empty()
    {
        return false;
    }
    let nominal = crate::morph::prefer_project_analyses(analyses_for_token(modifier));
    nominal.iter().any(|a| {
        a.pos == PartOfSpeech::Noun
            && !a.has_grammeme(Grammeme::ProperName)
            // Restrict the alternative to plural noun readings; singular
            // substantivized adjectives ("новое") caused a regression.
            && a.features.number == Some(crate::morph::Number::Plural)
            && a.features.case.is_some_and(|case| {
                registry.allows_case(tokens[preposition].text, case)
                    == MorphCompatibility::Compatible
            })
    }) && heads.iter().any(|a| {
        a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Genitive)
    })
}
