/// Evaluate the lexical edge and all licensed reference alternatives at its
/// head. Only a unanimous negative permits a report. Choosing a replacement
/// is a stronger claim and must not erase an alternative intended referent.
fn resolve_nominal_attachment(
    facts: &LinguisticFactStore<'_>,
    edge: &AgreementGraphEdge<'_>,
) -> NominalAttachmentEvidence {
    use crate::morph::{AgreementRelationKind, MorphCompatibility, agreement_reading_support};
    use NominalAttachmentDecision::{Abstain, Accept, ReportAndRepair, ReportOnly};
    use NominalAttachmentReason as Reason;
    use NominalReferenceKind::Lexical;

    // In a graph edge the dependent is always on the left. The morph
    // relation for a relative, however, expects the antecedent first.
    let dependent = &edge.left;
    let head = &edge.right;
    let (relation, left, right) = match edge.kind {
        AgreementGraphEdgeKind::RelativePronounAntecedent => (
            AgreementRelationKind::RelativePronounAntecedent,
            head,
            dependent,
        ),
        AgreementGraphEdgeKind::PostpositiveParticipleHead => {
            (AgreementRelationKind::AdjectiveNoun, dependent, head)
        }
        _ => {
            return NominalAttachmentEvidence {
                decision: Abstain,
                reason: Reason::UnsupportedEdge,
                source: Lexical,
                alternatives: 0,
            };
        }
    };
    let candidates = facts.nominal_references().for_head(head.token_index);
    let evidence = |decision, reason, source| NominalAttachmentEvidence {
        decision,
        reason,
        source,
        alternatives: candidates.len(),
    };
    // Synthetic fronted relatives do not pass through graph construction.
    // Enforce the same confidence, token identity and island checks here.
    if !edge.blockers.is_empty()
        || !edge.confidence.is_actionable()
        || head.token_index >= dependent.token_index
        || facts.tokens().get(head.token_index.get()) != Some(&head.token)
        || facts.tokens().get(dependent.token_index.get()) != Some(&dependent.token)
        || !facts
            .islands()
            .can_link_tokens(head.token_index.get(), dependent.token_index.get())
    {
        return evidence(Abstain, Reason::BlockedEdge, Lexical);
    }
    if !matches!(&edge.constraint, MorphosyntacticConstraint::Agreement(c) if c.relation == relation)
    {
        return evidence(Abstain, Reason::IncompleteEvidence, Lexical);
    }
    let lexical = agreement_reading_support(relation, &left.analyses, &right.analyses);
    if lexical.role_ambiguous || head.analyses.is_empty() || dependent.analyses.is_empty() {
        return evidence(Abstain, Reason::IncompleteEvidence, Lexical);
    }
    if lexical.compatibility == MorphCompatibility::Compatible {
        return evidence(Accept, Reason::CompatibleReading, Lexical);
    }

    if edge.kind == AgreementGraphEdgeKind::RelativePronounAntecedent
        && head.analyses.iter().all(crate::morph::is_common_gender_person)
        && common_person_relative_is_supported(facts, edge)
    {
        return evidence(Accept, Reason::CompatiblePersonalGender, Lexical);
    }

    let mut unresolved = None;
    let mut competing = None;
    for candidate in candidates {
        match nominal_reference_support(candidate, edge, facts.ambiguity()) {
            None => continue,
            Some(MorphCompatibility::Compatible) => {
                return evidence(Accept, Reason::CompatibleGroup, candidate.kind);
            }
            Some(MorphCompatibility::Unknown) => {
                unresolved.get_or_insert(candidate.kind);
            }
            Some(MorphCompatibility::Incompatible) => {
                competing.get_or_insert(candidate.kind);
            }
        }
    }
    if let Some(kind) = unresolved {
        return evidence(Abstain, Reason::AmbiguousGroup, kind);
    }
    if lexical.compatibility != MorphCompatibility::Incompatible || !edge.is_conflict() {
        return evidence(Abstain, Reason::IncompleteEvidence, Lexical);
    }
    if let Some(kind) = competing {
        return evidence(ReportOnly, Reason::AmbiguousTarget, kind);
    }
    if !nominal_target_is_unique(&head.analyses)
        || (edge.kind == AgreementGraphEdgeKind::RelativePronounAntecedent
            && head.analyses.iter().any(crate::morph::is_common_gender_person))
    {
        return evidence(ReportOnly, Reason::AmbiguousTarget, Lexical);
    }
    evidence(ReportAndRepair, Reason::UnanimousConflict, Lexical)
}

/// The intended number/gender must be stable across the noun readings.
/// Case selection and inflection generation remain the repairer's job.
fn nominal_target_is_unique(heads: &[crate::morph::MorphAnalysis]) -> bool {
    let Some(first) = heads.first() else {
        return false;
    };
    let Some(number) = first.features.number else {
        return false;
    };
    heads.iter().all(|head| {
        head.lemma == first.lemma
            && head.features.number == Some(number)
            && (number == crate::morph::Number::Plural
                || (head.features.gender.is_some()
                    && head.features.gender == first.features.gender))
    })
}

/// None means that projection has removed all the noun readings that
/// licensed this candidate. Never let an unrelated homonym provide support.
fn nominal_reference_support(
    candidate: &NominalReferenceCandidate,
    edge: &AgreementGraphEdge<'_>,
    ambiguity: &AmbiguityModel<'_>,
) -> Option<crate::morph::MorphCompatibility> {
    use crate::morph::MorphCompatibility::{Compatible, Incompatible, Unknown};
    let mut support = None;
    for head in &candidate.head_readings {
        if !edge.right.analyses.contains(head) {
            continue;
        }
        if matches!(
            candidate.kind,
            NominalReferenceKind::Disjunctive | NominalReferenceKind::UnresolvedCoordination
        ) {
            return Some(Unknown);
        }
        for dependent in &edge.left.analyses {
            // Preserve correlation: no borrowing plural from one reading
            // and compatible case from another reading of the same form.
            match plural_reference_pair(candidate, edge.kind, head, dependent, ambiguity) {
                Compatible => return Some(Compatible),
                Unknown => support = Some(Unknown),
                Incompatible => {
                    support.get_or_insert(Incompatible);
                }
            }
        }
    }
    support
}

fn plural_reference_pair(
    candidate: &NominalReferenceCandidate,
    kind: AgreementGraphEdgeKind,
    head: &crate::morph::MorphAnalysis,
    dependent: &crate::morph::MorphAnalysis,
    ambiguity: &AmbiguityModel<'_>,
) -> crate::morph::MorphCompatibility {
    use crate::morph::MorphCompatibility::{Compatible, Incompatible, Unknown};
    use crate::morph::{Case, Number, case_compatibility};
    match dependent.features.number {
        Some(Number::Singular) => return Incompatible,
        None => return Unknown,
        Some(Number::Plural) => {}
    }
    if kind == AgreementGraphEdgeKind::RelativePronounAntecedent {
        // Relative case is controlled by the subordinate clause.
        return Compatible;
    }
    let Some(case) = head.features.case else {
        return Unknown;
    };
    if candidate.shared_cases.is_empty() {
        return Unknown;
    }
    if !candidate.shared_cases.contains(&case) {
        return Incompatible;
    }
    let case_support = case_compatibility(Some(case), dependent.features.case);
    if case_support != Compatible || case != Case::Accusative {
        return case_support;
    }

    let Some(animacy) = head.features.animacy else {
        return Unknown;
    };
    if candidate.kind == NominalReferenceKind::Additive {
        // The rightmost noun cannot decide animacy for a mixed group.
        for &member in &candidate.members {
            if member == candidate.head {
                continue;
            }
            let mut readings = ambiguity
                .analyses_for_token(member)
                .iter()
                .filter(|a| {
                    a.pos == crate::morph::PartOfSpeech::Noun && a.features.case == Some(case)
                })
                .peekable();
            if readings.peek().is_none() || !readings.all(|a| a.features.animacy == Some(animacy)) {
                return Unknown;
            }
        }
    }
    match dependent.features.animacy {
        Some(observed) if observed == animacy => Compatible,
        Some(_) => Incompatible,
        None => Unknown,
    }
}

/// Require an independent, unanimous personal gender. The predicate *inside*
/// the relative clause can have a different subject, so never use it here.
fn common_person_predicate_gender(
    readings: &[crate::morph::MorphAnalysis],
) -> Option<crate::morph::Gender> {
    use crate::morph::{Gender, PartOfSpeech};
    let gender = readings.first()?.features.gender?;
    (matches!(gender, Gender::Masculine | Gender::Feminine)
        && readings.iter().all(|a| {
            a.pos == PartOfSpeech::Verb
                && a.requires_subject_gender_agreement()
                && a.features.gender == Some(gender)
        }))
    .then_some(gender)
}

fn common_person_relative_is_supported(
    facts: &LinguisticFactStore<'_>,
    edge: &AgreementGraphEdge<'_>,
) -> bool {
    use crate::morph::{Case, Number};

    let head = edge.right.token_index;
    let dependent = edge.left.token_index;
    let Some(clause) = facts.relative_clauses().iter().find(|clause| {
        clause.antecedent.token_index == head
            && clause.relative_pronoun.token_index == dependent
            && clause.is_actionable()
            && clause.explicit_closing_comma
    }) else {
        return false;
    };
    let Some(gender) = clause.main_predicate.as_ref()
        .and_then(|term| common_person_predicate_gender(&term.analyses))
    else {
        return false;
    };
    // A modified or embedded noun is not a bare subject. Only extend a
    // sentence-initial subject through an agreeing, adjacent modifier.
    if !is_sentence_initial(facts.tokens(), head.get()) {
        let Some(index) = previous_adjacent_word_index(facts.tokens(), head.get()) else {
            return false;
        };
        let mut modifiers = facts.ambiguity()
            .analyses_for_token(crate::analysis::TokenIndex::new(index))
            .iter()
            .filter(|a| is_full_modifier(a) && a.features.case == Some(Case::Nominative))
            .peekable();
        if !is_sentence_initial(facts.tokens(), index)
            || modifiers.peek().is_none()
            || !modifiers.all(|a| {
                a.features.number == Some(Number::Singular) && a.features.gender == Some(gender)
            })
        {
            return false;
        }
    }
    edge.left.analyses.iter().any(|a| {
        a.lemma == "который"
            && a.pos.can_modify_noun()
            && a.features.number == Some(Number::Singular)
            && a.features.gender == Some(gender)
    })
}
