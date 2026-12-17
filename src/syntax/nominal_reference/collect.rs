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
        .filter_map(|group| reference_from_nominal_group(tokens, ambiguity, islands, group))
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

/// A syntactic group can greedily include a noun from a possessive
/// relative ("адреса которых …"), or skip over a relative misread as a
/// modifier and include its subject ("которые мы проверили"). Neither
/// boundary depends on the relative's number or gender.
fn nominal_relative_boundary(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    comma: usize,
    front: &CoordinationMember<'_>,
) -> bool {
    use crate::morph::PartOfSpeech;
    let start = front.token_index.get();
    let Some(first) = next_non_whitespace_index(tokens, comma) else {
        return false;
    };
    let readings = |index| ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index));
    if first < start && readings(first).iter().any(is_relative_pronoun_reading) {
        if following_word_after_plain_gap(tokens, first) != Some(start)
            || !readings(first).iter().all(is_relative_pronoun_reading)
        {
            return false;
        }
        let Some(predicate) = bounded_relative_predicate(tokens, first, readings) else {
            return false;
        };
        return predicate > start
            && islands.can_link_tokens(comma, predicate)
            && readings(predicate)
                .iter()
                .all(|a| a.pos == PartOfSpeech::Verb)
            && front.analyses.iter().any(|a| {
                a.features.case == Some(crate::morph::Case::Nominative)
                    && readings(predicate)
                        .iter()
                        .any(|p| subject_predicate_pair_is_compatible(a, p))
            });
    }
    let preposition = crate::morph::is_known_russian_preposition(front.token.text)
        || front
            .analyses
            .iter()
            .any(|a| a.pos == PartOfSpeech::Preposition);
    if !preposition {
        // A genitive dependent can intervene: "скорость работы которых".
        let mut index = start;
        for _ in 0..3 {
            let Some(next) = following_word_after_plain_gap(tokens, index) else {
                return false;
            };
            if readings(next).iter().any(is_relative_pronoun_reading) {
                return contextual_fronted_relative(tokens, ambiguity, islands, next)
                    .is_some_and(|w| w.comma_index == comma && w.front_index == start);
            }
            index = next;
        }
        return false;
    }
    // A homonymous preposition can itself look like a third noun.
    let Some(relative) = following_word_after_plain_gap(tokens, start) else {
        return false;
    };
    if !readings(relative).iter().any(is_relative_pronoun_reading) {
        return false;
    }
    let Some((predicate, _)) = next_proven_predicate(tokens, ambiguity, relative, 6) else {
        return false;
    };
    islands.can_link_tokens(start, predicate)
        && !gap_has_newline(tokens, start, predicate)
        && tokens[relative + 1..predicate]
            .iter()
            .all(|token| matches!(token.kind, TokenKind::Word | TokenKind::Whitespace))
}

fn reference_from_nominal_group(
    tokens: &[Token<'_>],
    ambiguity: &AmbiguityModel<'_>,
    islands: &SyntacticIslandMap,
    group: &CoordinationGroup<'_>,
) -> Option<NominalReferenceCandidate> {
    if group.kind != CoordinationGroupKind::NominalSubject
        || !group.is_actionable()
        || gap_has_newline(tokens, group.start_token(), group.end_token())
    {
        return None;
    }
    let end = group
        .connectors
        .iter()
        .zip(group.members.iter().skip(1))
        .position(|(connector, front)| {
            connector.kind == CoordinationConnectorKind::Comma
                && nominal_relative_boundary(
                    tokens,
                    ambiguity,
                    islands,
                    connector.token_index.get(),
                    front,
                )
        })
        .unwrap_or(group.connectors.len());
    if end == 0 {
        return None;
    }
    let members = &group.members[..=end];
    let connectors = &group.connectors[..end];
    let kind = if additive_subject_coordination(members, connectors)
        && connectors.iter().all(|c| c.preceding_comma_span.is_none())
    {
        NominalReferenceKind::Additive
    } else if connectors.iter().all(|c| {
        c.kind == CoordinationConnectorKind::Comma
            || nominal_conjunction_kind(c.token.text) == Some(NominalReferenceKind::Disjunctive)
    }) && connectors
        .iter()
        .any(|c| c.kind != CoordinationConnectorKind::Comma)
    {
        NominalReferenceKind::Disjunctive
    } else {
        NominalReferenceKind::UnresolvedCoordination
    };
    let (head, rest) = members.split_last()?;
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
        members: members.iter().map(|m| m.token_index).collect(),
        connectors: connectors.iter().map(|c| c.token_index).collect(),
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
    // A relative does not agree with the antecedent in case or animacy.
    // The attachment policy checks mixed accusatives for participles only.
    nominal_head_witness(b)
        && crate::morph::case_compatibility(a.features.case, b.features.case)
            == crate::morph::MorphCompatibility::Compatible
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
