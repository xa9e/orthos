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
