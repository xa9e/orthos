fn coordination_members_share_role(
    members: &[CoordinationMember<'_>],
    candidate: &CoordinationMember<'_>,
) -> bool {
    let modifier_series = member_can_modify_noun(candidate)
        && members.iter().all(member_can_modify_noun);
    let nominal_series = member_can_be_nominal_subject(candidate)
        && members.iter().all(member_can_be_nominal_subject);
    let predicate_series = member_can_be_predicate(candidate)
        && members.iter().all(member_can_be_predicate);
    modifier_series || nominal_series || predicate_series
}

fn infer_coordination_kind(
    members: &[CoordinationMember<'_>],
    head_context: Option<&CoordinationHeadContext<'_>>,
) -> CoordinationGroupKind {
    if members.iter().all(member_can_modify_noun) && head_context.is_some() {
        return CoordinationGroupKind::ModifierSeries;
    }
    if members.iter().all(member_can_be_nominal_subject) {
        return CoordinationGroupKind::NominalSubject;
    }
    if members.iter().all(member_can_be_predicate) {
        return CoordinationGroupKind::PredicateSeries;
    }
    CoordinationGroupKind::Unknown
}


fn infer_coordination_agreement_number(
    kind: CoordinationGroupKind,
    members: &[CoordinationMember<'_>],
    connectors: &[CoordinationConnector<'_>],
) -> Option<crate::morph::Number> {
    if members.len() < 2 {
        return None;
    }
    match kind {
        CoordinationGroupKind::NominalSubject
            if additive_subject_coordination(members, connectors) =>
        {
            Some(crate::morph::Number::Plural)
        }
        CoordinationGroupKind::NominalSubject => None,
        CoordinationGroupKind::ModifierSeries | CoordinationGroupKind::PredicateSeries => {
            member_common_number(members)
        }
        CoordinationGroupKind::Unknown => None,
    }
}

fn additive_subject_coordination(
    members: &[CoordinationMember<'_>],
    connectors: &[CoordinationConnector<'_>],
) -> bool {
    if members.len() < 2 || connectors.len() + 1 != members.len() {
        return false;
    }
    let Some(last) = connectors.last() else {
        return false;
    };
    if last.kind != CoordinationConnectorKind::SingleConjunction
        || lower_ru(last.token.text) != "и"
    {
        return false;
    }
    connectors[..connectors.len() - 1]
        .iter()
        .all(|connector| connector.kind == CoordinationConnectorKind::Comma)
}

fn member_common_number(members: &[CoordinationMember<'_>]) -> Option<crate::morph::Number> {
    let mut intersection: Option<BTreeSet<crate::morph::Number>> = None;
    for member in members {
        let values = member
            .analyses
            .iter()
            .filter_map(|analysis| analysis.features.number)
            .collect::<BTreeSet<_>>();
        if values.is_empty() {
            return None;
        }
        intersection = Some(match intersection {
            Some(current) => current.intersection(&values).copied().collect(),
            None => values,
        });
    }
    intersection.and_then(|values| {
        if values.len() == 1 {
            values.iter().next().copied()
        } else {
            None
        }
    })
}

fn shared_coordination_cases(members: &[CoordinationMember<'_>]) -> Vec<crate::morph::Case> {
    let mut intersection: Option<BTreeSet<crate::morph::Case>> = None;
    for member in members {
        let values = member
            .analyses
            .iter()
            .filter_map(|analysis| analysis.features.case)
            .collect::<BTreeSet<_>>();
        if values.is_empty() {
            return Vec::new();
        }
        intersection = Some(match intersection {
            Some(current) => current.intersection(&values).copied().collect(),
            None => values,
        });
    }
    intersection
        .unwrap_or_default()
        .into_iter()
        .collect::<Vec<_>>()
}

fn member_can_modify_noun(member: &CoordinationMember<'_>) -> bool {
    !member.analyses.is_empty() && member.analyses.iter().all(|analysis| analysis.pos.can_modify_noun())
}

fn member_can_be_nominal_subject(member: &CoordinationMember<'_>) -> bool {
    member.analyses.iter().any(|analysis| {
        matches!(analysis.pos, crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun)
            && !matches!(analysis.features.case, Some(case) if case != crate::morph::Case::Nominative)
    })
}

fn member_can_be_predicate(member: &CoordinationMember<'_>) -> bool {
    member
        .analyses
        .iter()
        .any(|analysis| matches!(analysis.pos, crate::morph::PartOfSpeech::Verb | crate::morph::PartOfSpeech::Predicative))
}

pub(crate) fn is_coordination_conjunction(value: &str) -> bool {
    matches!(lower_ru(value).as_str(), "и" | "или" | "либо" | "ни" | "да" | "а" | "но" | "зато")
}

/// Local evidence for a singular surface noun shared by two contrastive
/// attributes. The result is a set of licensed *singular* head readings,
/// not a change to the lexical number or a forced plural interpretation.
pub(crate) fn contrastive_shared_head_readings(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    head: usize,
) -> Option<(usize, Vec<crate::morph::MorphAnalysis>)> {
    use crate::morph::{Number, PartOfSpeech};
    let second = previous_adjacent_word_index(tokens, head)?;
    let connector = previous_adjacent_word_index(tokens, second)?;
    let first = previous_adjacent_word_index(tokens, connector)?;
    if lower_ru(tokens[connector].text) != "и"
        || !islands.can_link_tokens(first, head)
        || [(first, connector), (connector, second), (second, head)].iter().any(|&(left, right)| {
            following_word_after_plain_gap(tokens, left) != Some(right)
                || !gap_blockers_after(tokens, left).is_empty()
        })
    {
        return None;
    }
    let readings = |index| crate::morph::prefer_project_analyses(
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index)).to_vec(),
    );
    let heads = readings(head);
    if heads.is_empty() || !heads.iter().all(|a| {
        a.pos == PartOfSpeech::Noun && a.lemma == heads[0].lemma
            && a.features.number == Some(Number::Singular)
            && a.features.case.is_some() && a.features.gender.is_some()
    }) {
        return None;
    }
    let left = readings(first);
    let right = readings(second);
    let compatible = heads.into_iter().filter(|noun| {
        let Some(a) = contrastive_attribute_class(&left, noun) else { return false; };
        let Some(b) = contrastive_attribute_class(&right, noun) else { return false; };
        a.0 == b.0 && a.1 != b.1
    }).collect::<Vec<_>>();
    (!compatible.is_empty()).then_some((first, compatible))
}

fn contrastive_attribute_class(
    readings: &[crate::morph::MorphAnalysis],
    noun: &crate::morph::MorphAnalysis,
) -> Option<(u8, bool)> {
    use crate::morph::{AdjectiveForm, Case, Number, PartOfSpeech};
    let mut class = None;
    let mut compatible = false;
    for a in readings {
        // E.g. "второй" also has an instrumental noun reading (втора).
        // It cannot independently fill the same nominative/accusative slot.
        if a.pos == PartOfSpeech::Noun
            && matches!(noun.features.case, Some(Case::Nominative | Case::Accusative))
            && matches!(a.features.case, Some(Case::Genitive | Case::Dative | Case::Instrumental | Case::Prepositional))
        {
            continue;
        }
        if a.pos != PartOfSpeech::Adjective
            || a.features.adjective_form != Some(AdjectiveForm::Full)
            || a.features.number != Some(Number::Singular)
            || a.features.case.is_none()
        {
            return None;
        }
        let current = contrastive_modifier_class(&a.lemma)?;
        if class.is_some_and(|previous| previous != current) {
            return None;
        }
        class = Some(current);
        compatible |= a.features.gender == noun.features.gender
            && a.features.case == noun.features.case
            && crate::morph::can_agree_as_adj_noun(a, noun);
    }
    if compatible { class } else { None }
}

pub(crate) fn contrastive_shared_head_plural_alternative(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    edge: &AgreementGraphEdge<'_>,
    require_shared_case: bool,
) -> bool {
    use crate::morph::{Case, Number};
    let Some((_, heads)) = contrastive_shared_head_readings(
        tokens, ambiguity, islands, edge.right.token_index.get(),
    ) else { return false; };
    heads.iter().any(|noun| {
        edge.right.analyses.iter().any(|head| {
            head.lemma == noun.lemma && head.features.case == noun.features.case
                && head.features.number == noun.features.number
                && head.features.gender == noun.features.gender
        }) && edge.left.analyses.iter().any(|modifier| {
            modifier.features.number == Some(Number::Plural)
                && (!require_shared_case || (
                    modifier.features.case == noun.features.case
                    && (noun.features.case != Some(Case::Accusative)
                        || modifier.features.animacy.zip(noun.features.animacy)
                            .is_none_or(|(left, right)| left == right))
                ))
        })
    })
}

/// Reviewed opposing roles rather than arbitrary pairs of different
/// adjectives: "новый и дорогой компьютер" is not sufficient evidence.
fn contrastive_modifier_class(lemma: &str) -> Option<(u8, bool)> {
    Some(match lower_ru(lemma).as_str() {
        "основной" | "основный" => (0, false),
        "резервный" => (0, true),
        "левый" => (1, false),
        "правый" => (1, true),
        "первый" => (2, false),
        "второй" => (2, true),
        "верхний" => (3, false),
        "нижний" => (3, true),
        "внутренний" => (4, false),
        "внешний" => (4, true),
        _ => return None,
    })
}
