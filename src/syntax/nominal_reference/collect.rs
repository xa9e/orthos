/// Collect structural alternatives once, independently of the attachment
/// being checked. A plural relative or participle cannot establish its own
/// antecedent; the overt noun and its case witnesses must already be present.
fn collect_nominal_references(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    groups: &[CoordinationGroup<'_>],
) -> Vec<NominalReferenceCandidate> {
    let mut out = groups
        .iter()
        .filter_map(|group| reference_from_nominal_group(tokens, group))
        .collect::<Vec<_>>();

    // Subject coordination cannot represent oblique complements. It also
    // misses genuine modifier pairs when a modifier has a noun homonym.
    // Probe only adjacent words around a conjunction, never arbitrary pairs.
    for word in ambiguity.token_ambiguities() {
        let Some(kind) = nominal_conjunction_kind(word.token.text) else {
            continue;
        };
        let connector = word.token_index.get();
        let Some(second) = following_word_after_plain_gap(tokens, connector) else {
            continue;
        };
        if kind == NominalReferenceKind::Additive
            && let Some(head) = following_word_after_plain_gap(tokens, second)
            && let Some((first, readings)) =
                contrastive_shared_head_readings(tokens, ambiguity, islands, head)
        {
            out.push(NominalReferenceCandidate {
                head: crate::analysis::TokenIndex::new(head),
                kind: NominalReferenceKind::SharedHead,
                members: [first, second]
                    .map(crate::analysis::TokenIndex::new)
                    .to_vec(),
                connectors: vec![word.token_index],
                shared_cases: readings.iter().filter_map(|a| a.features.case).collect(),
                head_readings: readings,
            });
        }
        if let Some(pair) =
            reference_from_oblique_pair(tokens, ambiguity, islands, kind, word.token_index, second)
        {
            out.push(pair);
        }
    }
    out
}

fn nominal_conjunction_kind(surface: &str) -> Option<NominalReferenceKind> {
    // Cheap reject on a whole-document path; do not allocate a lowercase
    // String for every word in a document just to find three conjunctions.
    match surface {
        "и" | "И" => Some(NominalReferenceKind::Additive),
        _ if surface.starts_with(['и', 'И', 'л', 'Л'])
            && matches!(lower_ru(surface).as_str(), "или" | "либо") =>
        {
            Some(NominalReferenceKind::Disjunctive)
        }
        _ => None,
    }
}

fn reference_from_nominal_group(
    tokens: &[Token<'_>],
    group: &CoordinationGroup<'_>,
) -> Option<NominalReferenceCandidate> {
    use crate::morph::Number;
    if group.kind != CoordinationGroupKind::NominalSubject
        || !group.is_actionable()
        || gap_has_newline(tokens, group.start_token(), group.end_token())
    {
        return None;
    }
    let kind = if group.agreement_number == Some(Number::Plural)
        && group
            .connectors
            .iter()
            .all(|c| c.preceding_comma_span.is_none())
    {
        NominalReferenceKind::Additive
    } else if group.connectors.iter().all(|c| {
        c.kind == CoordinationConnectorKind::Comma
            || nominal_conjunction_kind(c.token.text) == Some(NominalReferenceKind::Disjunctive)
    }) && group
        .connectors
        .iter()
        .any(|c| c.kind != CoordinationConnectorKind::Comma)
    {
        NominalReferenceKind::Disjunctive
    } else {
        NominalReferenceKind::UnresolvedCoordination
    };
    let (head, rest) = group.members.split_last()?;
    let readings = head
        .analyses
        .iter()
        .filter(|a| {
            nominal_head_witness(a)
                && rest
                    .iter()
                    .all(|member| member.analyses.iter().any(|b| nominal_case_witness(a, b)))
        })
        .cloned()
        .collect::<Vec<_>>();
    if readings.is_empty() {
        return None;
    }
    Some(NominalReferenceCandidate {
        head: head.token_index,
        kind,
        members: group.members.iter().map(|m| m.token_index).collect(),
        connectors: group.connectors.iter().map(|c| c.token_index).collect(),
        shared_cases: readings.iter().filter_map(|a| a.features.case).collect(),
        head_readings: readings,
    })
}

fn nominal_head_witness(a: &crate::morph::MorphAnalysis) -> bool {
    matches!(
        a.pos,
        crate::morph::PartOfSpeech::Noun | crate::morph::PartOfSpeech::Pronoun
    ) && a.features.number.is_some()
        && a.features.case.is_some()
}

/// Do not use group.shared_cases: that intersection includes *all* parts
/// of speech and can borrow a case from an unrelated homonym.
fn nominal_case_witness(a: &crate::morph::MorphAnalysis, b: &crate::morph::MorphAnalysis) -> bool {
    nominal_head_witness(b)
        && a.features.case == b.features.case
        && (a.features.case != Some(crate::morph::Case::Accusative)
            || a.features
                .animacy
                .zip(b.features.animacy)
                .is_none_or(|(x, y)| x == y))
}

fn reference_from_oblique_pair(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    kind: NominalReferenceKind,
    connector: crate::analysis::TokenIndex,
    second: usize,
) -> Option<NominalReferenceCandidate> {
    use crate::morph::{Case, PartOfSpeech};
    let first = previous_adjacent_word_index(tokens, connector.get())?;
    if following_word_after_plain_gap(tokens, first) != Some(connector.get())
        || gap_has_newline(tokens, first, second)
        || !islands.can_link_tokens(first, second)
    {
        return None;
    }
    let first = crate::analysis::TokenIndex::new(first);
    let head = crate::analysis::TokenIndex::new(second);
    let left = ambiguity.analyses_for_token(first);
    let right = ambiguity.analyses_for_token(head);
    if [left, right].iter().any(|readings| {
        readings.is_empty()
            || !readings.iter().all(|a| {
                a.pos == PartOfSpeech::Noun
                    && nominal_head_witness(a)
                    && a.lemma == readings[0].lemma
            })
    }) || [left, right].iter().all(|readings| {
        readings
            .iter()
            .any(|a| a.features.case == Some(Case::Nominative))
    }) {
        // Do not re-introduce a suffix of an existing subject series or
        // turn a blocked nominal-subject group into an actionable pair.
        return None;
    }
    let readings = right
        .iter()
        .filter(|a| left.iter().any(|b| nominal_case_witness(a, b)))
        .cloned()
        .collect::<Vec<_>>();
    if readings.is_empty() {
        return None;
    }
    Some(NominalReferenceCandidate {
        head,
        kind,
        members: vec![first, head],
        connectors: vec![connector],
        shared_cases: readings.iter().filter_map(|a| a.features.case).collect(),
        head_readings: readings,
    })
}
