#[allow(clippy::too_many_arguments)]
fn morphosyntactic_relation<'a>(
    kind: MorphosyntacticRelationKind,
    governor_role: MorphosyntacticRole,
    governor_index: usize,
    governor_token: Token<'a>,
    governor_analyses: Vec<crate::morph::MorphAnalysis>,
    dependent_role: MorphosyntacticRole,
    dependent_index: usize,
    dependent_token: Token<'a>,
    dependent_analyses: Vec<crate::morph::MorphAnalysis>,
    span: Span,
    confidence: SyntaxConfidence,
    blockers: Vec<SyntaxRelationBlocker>,
    constraint: MorphosyntacticConstraint,
) -> MorphosyntacticRelation<'a> {
    MorphosyntacticRelation {
        kind,
        governor: MorphosyntacticTerm {
            token_index: crate::analysis::TokenIndex::new(governor_index),
            token: governor_token,
            role: governor_role,
            analyses: governor_analyses,
        },
        dependent: MorphosyntacticTerm {
            token_index: crate::analysis::TokenIndex::new(dependent_index),
            token: dependent_token,
            role: dependent_role,
            analyses: dependent_analyses,
        },
        span,
        confidence: downgrade_confidence_for_unknown_constraint(confidence, &constraint),
        blockers,
        constraint,
    }
}

fn downgrade_confidence_for_unknown_constraint(
    confidence: SyntaxConfidence,
    constraint: &MorphosyntacticConstraint,
) -> SyntaxConfidence {
    if matches!(constraint.compatibility(), crate::morph::MorphCompatibility::Unknown)
        && confidence.is_actionable()
    {
        SyntaxConfidence::Weak
    } else {
        confidence
    }
}

fn token_index_by_span(tokens: &[Token<'_>], span: Span) -> Option<usize> {
    tokens.iter().position(|token| token.span == span)
}

fn dedup_relations(relations: &mut Vec<MorphosyntacticRelation<'_>>) {
    let mut seen = BTreeSet::new();
    relations.retain(|relation| {
        seen.insert((
            relation.kind,
            relation.governor.token.span.start,
            relation.governor.token.span.end,
            relation.dependent.token.span.start,
            relation.dependent.token.span.end,
            relation.span.start,
            relation.span.end,
        ))
    });
}

fn subsumed_by_longer_compound<'a>(
    candidate: &QuantifiedNominalGroupCandidate<'a>,
    all: &[QuantifiedNominalGroupCandidate<'a>],
) -> bool {
    all.iter().any(|other| {
        let longer_numeral_same_group = other.numeral_phrase.components.len()
            > candidate.numeral_phrase.components.len()
            && other.numeral_phrase.start_token() <= candidate.numeral_phrase.start_token()
            && other.numeral_phrase.end_token() >= candidate.numeral_phrase.end_token()
            && other.group.end_token() == candidate.group.end_token();
        let same_numeral_longer_group = other.numeral_phrase.start_token()
            == candidate.numeral_phrase.start_token()
            && other.numeral_phrase.end_token() == candidate.numeral_phrase.end_token()
            && other.group.end_token() > candidate.group.end_token();
        longer_numeral_same_group || same_numeral_longer_group
    })
}
