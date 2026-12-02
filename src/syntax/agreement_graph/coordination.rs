fn coordinated_subject_predicate_edge<'a>(
    group: &CoordinationGroup<'a>,
    morphosyntax: &MorphosyntaxDocument<'a>,
    islands: &SyntacticIslandMap,
    tokens: &[Token<'a>],
) -> Option<AgreementGraphEdge<'a>> {
    if group.kind != CoordinationGroupKind::NominalSubject
        || group.agreement_number != Some(crate::morph::Number::Plural)
        || !coordinated_subject_cases_are_safe(group)
        || coordinated_subject_requires_person_resolution(group)
        || coordinated_subject_has_competing_clause_relation(group, morphosyntax)
        || coordinated_subject_has_object_clause_alternative(group, morphosyntax, tokens)
        || !group.is_actionable()
    {
        return None;
    }
    let predicate = group.head_context.as_ref()?;
    let predicate_analyses = project_coordinated_predicate_analyses(
        &predicate.analyses,
        tokens,
        predicate.token_index.get(),
    )?;
    let check = coordinated_subject_predicate_number_check(&predicate_analyses);
    if check.compatibility == crate::morph::MorphCompatibility::Unknown {
        return None;
    }

    let mut blockers = group.blockers.clone();
    blockers.extend(boundary_blockers_for_link(
        group.end_token(),
        predicate.token_index.get(),
        islands,
    ));
    let first = group.members.first()?;
    let mut edge = AgreementGraphEdge {
        kind: AgreementGraphEdgeKind::CoordinatedSubjectPredicate,
        left: MorphosyntacticTerm {
            token_index: first.token_index,
            token: first.token.clone(),
            role: MorphosyntacticRole::Subject,
            analyses: first.analyses.clone(),
        },
        right: MorphosyntacticTerm {
            token_index: predicate.token_index,
            token: predicate.token.clone(),
            role: MorphosyntacticRole::Predicate,
            analyses: predicate_analyses,
        },
        span: Span::new(group.span.start, predicate.token.span.end),
        constraint: MorphosyntacticConstraint::Agreement(check),
        confidence: group.confidence,
        blockers,
    };
    finalize_edge_safety(&mut edge);
    Some(edge)
}

fn coordinated_subject_has_competing_clause_relation(
    group: &CoordinationGroup<'_>,
    morphosyntax: &MorphosyntaxDocument<'_>,
) -> bool {
    let head_index = group.head_context.as_ref().map(|head| head.token_index);
    group.members.iter().any(|member| {
        morphosyntax.relations().iter().any(|relation| {
            relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
                && relation.is_actionable()
                && relation.governor.role == MorphosyntacticRole::Subject
                && relation.governor.token_index == member.token_index
                && Some(relation.dependent.token_index) != head_index
        })
    })
}

// In S V O (,) и S V, a nominative/accusative homonym can be
// the object of the preceding predicate, not a member of a plural subject.
// Require independent evidence of the preceding clause and its valency.
fn coordinated_subject_has_object_clause_alternative(
    group: &CoordinationGroup<'_>,
    morphosyntax: &MorphosyntaxDocument<'_>,
    tokens: &[Token<'_>],
) -> bool {
    use crate::morph::{Case, MorphCompatibility, PartOfSpeech};
    let [first, second] = group.members.as_slice() else {
        return false;
    };
    let Some(head) = group.head_context.as_ref() else {
        return false;
    };
    let Some(previous) = previous_adjacent_word_index(tokens, first.token_index.get()) else {
        return false;
    };
    if !second.analyses.iter().any(|subject| {
        subject.features.case == Some(Case::Nominative)
            && head.analyses.iter().any(|predicate| {
                crate::morph::subject_predicate_agreement_check(subject, predicate)
                    .compatibility == MorphCompatibility::Compatible
            })
    }) {
        return false;
    }
    morphosyntax.relations().iter().any(|relation| {
        relation.kind == MorphosyntacticRelationKind::SubjectPredicateAgreement
            && relation.is_actionable()
            && relation.constraint.compatibility() == MorphCompatibility::Compatible
            && relation.governor.token_index.get() < previous
            && relation.dependent.token_index.get() == previous
            && direct_entries_for_verb_governor(
                relation.dependent.token.text,
                &relation.dependent.analyses,
                &SYNTAX_VERB_GOVERNMENT,
            ).iter().any(|entry| {
                first.analyses.iter().any(|analysis| {
                    analysis.pos == PartOfSpeech::Noun
                        && analysis.features.case.is_some_and(|case| {
                            case != Case::Nominative && entry.allowed_cases.contains(&case)
                        })
                })
            })
    })
}

fn coordinated_subject_cases_are_safe(group: &CoordinationGroup<'_>) -> bool {
    if group.shared_cases.as_slice() == [crate::morph::Case::Nominative] {
        return true;
    }
    if !group.shared_cases.contains(&crate::morph::Case::Nominative)
        || !group.shared_cases.contains(&crate::morph::Case::Accusative)
        || group.shared_cases.iter().any(|case| {
            !matches!(case, crate::morph::Case::Nominative | crate::morph::Case::Accusative)
        })
    {
        return false;
    }
    group.members.iter().all(|member| {
        let nominal = member
            .analyses
            .iter()
            .filter(|analysis| analysis.pos == crate::morph::PartOfSpeech::Noun)
            .collect::<Vec<_>>();
        !nominal.is_empty()
            && nominal.iter().any(|analysis| {
                analysis.features.case == Some(crate::morph::Case::Nominative)
            })
            && nominal.iter().any(|analysis| {
                analysis.features.case == Some(crate::morph::Case::Accusative)
                    && analysis.features.animacy == Some(crate::morph::Animacy::Inanimate)
            })
            && nominal.iter().all(|analysis| {
                matches!(
                    analysis.features.case,
                    Some(crate::morph::Case::Nominative | crate::morph::Case::Accusative)
                )
            })
    })
}

fn coordinated_subject_requires_person_resolution(group: &CoordinationGroup<'_>) -> bool {
    group.members.iter().any(|member| {
        member.analyses.iter().any(|analysis| {
            matches!(
                analysis.features.person,
                Some(crate::morph::Person::First | crate::morph::Person::Second)
            )
        })
    })
}

fn project_coordinated_predicate_analyses(
    analyses: &[crate::morph::MorphAnalysis],
    tokens: &[Token<'_>],
    predicate_index: usize,
) -> Option<Vec<crate::morph::MorphAnalysis>> {
    if analyses.is_empty() {
        return None;
    }
    let predicates = analyses
        .iter()
        .filter(|analysis| {
            is_predicate_analysis(analysis)
                && analysis.features.mood != Some(crate::morph::Mood::Imperative)
        })
        .cloned()
        .collect::<Vec<_>>();
    if predicates.is_empty() {
        return None;
    }
    let non_predicates = analyses
        .iter()
        .filter(|analysis| !is_predicate_analysis(analysis))
        .collect::<Vec<_>>();
    if !non_predicates.is_empty()
        && (!token_is_sentence_final(tokens, predicate_index)
            || !non_predicates.iter().all(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Noun
                    | crate::morph::PartOfSpeech::Pronoun
                    | crate::morph::PartOfSpeech::Numeral
            ) && matches!(
                analysis.features.case,
                Some(case) if case != crate::morph::Case::Nominative
            )
        }))
    {
        return None;
    }
    Some(predicates)
}

fn coordinated_subject_predicate_number_check(
    predicates: &[crate::morph::MorphAnalysis],
) -> crate::morph::AgreementCheck {
    let mut check = crate::morph::AgreementCheck::compatible(
        crate::morph::AgreementRelationKind::SubjectPredicate,
    );
    if predicates.is_empty()
        || predicates.iter().any(|analysis| {
            !analysis.supports_subject_predicate_agreement()
                || analysis.features.mood == Some(crate::morph::Mood::Imperative)
        })
    {
        check.compatibility = crate::morph::MorphCompatibility::Unknown;
        return check;
    }

    let numbers = predicates
        .iter()
        .filter_map(|analysis| analysis.features.number)
        .collect::<BTreeSet<_>>();
    if numbers.contains(&crate::morph::Number::Plural) {
        return check;
    }
    if numbers.len() == 1 && numbers.contains(&crate::morph::Number::Singular) {
        check.compatibility = crate::morph::MorphCompatibility::Incompatible;
        check.conflicts.push(crate::morph::AgreementConflict {
            feature: crate::morph::AgreementFeatureKind::Number,
            left: format!("{:?}", crate::morph::Number::Plural),
            right: format!("{:?}", crate::morph::Number::Singular),
        });
        return check;
    }

    check.compatibility = crate::morph::MorphCompatibility::Unknown;
    check
}

/// The singular surface head alone does not determine agreement number.
/// A nominative plural participle attached to a contrastive shared-head
/// group supplies independent evidence of plural reference. Only bridge
/// a bounded, comma-closed participial phrase to an intransitive predicate.
fn contrastive_shared_head_subject_edges<'a>(
    tokens: &[Token<'a>],
    ambiguity: &AmbiguityModel<'a>,
    morphosyntax: &MorphosyntaxDocument<'a>,
    islands: &SyntacticIslandMap,
) -> Vec<AgreementGraphEdge<'a>> {
    use crate::morph::{Case, Grammeme, Mood, Number, PartOfSpeech};
    let readings = |index| crate::morph::prefer_project_analyses(
        ambiguity.analyses_for_token(crate::analysis::TokenIndex::new(index)).to_vec(),
    );
    let mut out = Vec::new();
    for relation in morphosyntax.relations_by_kind(MorphosyntacticRelationKind::PostpositiveParticipleAgreement) {
        if !relation.is_actionable() || relation.governor.analyses.is_empty()
            || !relation.governor.analyses.iter().all(|a| a.features.number == Some(Number::Plural))
            || !relation.governor.analyses.iter().any(|a| a.features.case == Some(Case::Nominative))
        {
            continue;
        }
        let head = relation.dependent.token_index.get();
        let participle = relation.governor.token_index.get();
        let Some((first, heads)) = contrastive_shared_head_readings(tokens, ambiguity, islands, head) else {
            continue;
        };
        if !is_sentence_initial(tokens, first)
            || !heads.iter().any(|a| a.features.case == Some(Case::Nominative))
        {
            continue;
        }
        let Some(opening) = next_non_whitespace_index(tokens, head) else { continue; };
        if tokens[opening].kind != TokenKind::Punctuation || tokens[opening].text != ","
            || next_non_whitespace_index(tokens, opening) != Some(participle)
            || gap_has_newline(tokens, head, participle)
        {
            continue;
        }
        let Some(predicate) = bounded_shared_head_main_predicate(tokens, participle, &readings) else {
            continue;
        };
        if !islands.can_link_tokens(first, predicate) {
            continue;
        }
        let predicates = readings(predicate);
        if !intransitive_predicate_locks_postposed_subject(&predicates)
            || !predicates.iter().all(|a| {
                a.features.number.is_some()
                    && a.features.mood != Some(Mood::Imperative)
                    && !a.has_grammeme(Grammeme::Impersonal)
                    && !matches!(a.features.person, Some(crate::morph::Person::First | crate::morph::Person::Second))
            })
            || !shared_head_predicate_tail_is_unambiguous(tokens, predicate, &readings)
        {
            continue;
        }
        let check = coordinated_subject_predicate_number_check(&predicates);
        if check.compatibility == crate::morph::MorphCompatibility::Unknown {
            continue;
        }
        out.push(AgreementGraphEdge {
            kind: AgreementGraphEdgeKind::CoordinatedSubjectPredicate,
            left: MorphosyntacticTerm {
                token_index: crate::analysis::TokenIndex::new(head),
                token: tokens[head].clone(),
                role: MorphosyntacticRole::Subject,
                analyses: heads.into_iter().filter(|a| a.pos == PartOfSpeech::Noun && a.features.case == Some(Case::Nominative)).collect(),
            },
            right: MorphosyntacticTerm {
                token_index: crate::analysis::TokenIndex::new(predicate),
                token: tokens[predicate].clone(),
                role: MorphosyntacticRole::Predicate,
                analyses: predicates,
            },
            span: Span::new(tokens[first].span.start, tokens[predicate].span.end),
            constraint: MorphosyntacticConstraint::Agreement(check),
            confidence: SyntaxConfidence::Strong,
            blockers: Vec::new(),
        });
    }
    out
}

fn bounded_shared_head_main_predicate(
    tokens: &[Token<'_>],
    participle: usize,
    readings: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<usize> {
    let mut words = 0;
    for (index, token) in tokens.iter().enumerate().skip(participle + 1) {
        match token.kind {
            TokenKind::Whitespace if !token.text.contains(['\n', '\r']) => continue,
            TokenKind::Word => {
                words += 1;
                if words > 8 || readings(index).iter().any(|a| a.pos == crate::morph::PartOfSpeech::Verb && a.supports_subject_predicate_agreement()) {
                    return None;
                }
            }
            TokenKind::Punctuation if token.text == "," => {
                let next = next_non_whitespace_index(tokens, index)?;
                return (tokens[next].kind == TokenKind::Word && !gap_has_newline(tokens, index, next)).then_some(next);
            }
            _ => return None,
        }
    }
    None
}

/// Do not mistake a left-dislocated phrase for the subject of a later
/// clause with its own postposed subject. Unknown words or an unfinished
/// scan leave this construction unresolved rather than forcing agreement.
fn shared_head_predicate_tail_is_unambiguous(
    tokens: &[Token<'_>],
    predicate: usize,
    readings: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> bool {
    use crate::morph::{Case, PartOfSpeech};
    let mut words = 0;
    for (index, token) in tokens.iter().enumerate().skip(predicate + 1) {
        match token.kind {
            TokenKind::Whitespace if !token.text.contains(['\n', '\r']) => continue,
            TokenKind::Punctuation => return matches!(token.text, "." | "!" | "?"),
            TokenKind::Word => {
                words += 1;
                if words > 12 {
                    return false;
                }
                if preposition_has_local_nominal_complement(tokens, index, readings)
                    || previous_adjacent_word_index(tokens, index).is_some_and(|previous| {
                        preposition_has_local_nominal_complement(tokens, previous, readings)
                    })
                {
                    continue;
                }
                let analyses = readings(index);
                if analyses.is_empty() || analyses.iter().any(|a| {
                    matches!(a.pos, PartOfSpeech::Noun | PartOfSpeech::Pronoun | PartOfSpeech::Numeral)
                        && a.features.case == Some(Case::Nominative)
                        || a.pos == PartOfSpeech::Verb && a.supports_subject_predicate_agreement()
                }) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}
