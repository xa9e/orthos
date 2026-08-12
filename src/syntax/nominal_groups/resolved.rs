/// A modifier slot whose surviving morphology contains at least one reading
/// that can inhabit the nominal-modifier role.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedNominalModifierSlot<'a> {
    structural: NominalModifierSlot<'a>,
    analyses: Vec<crate::morph::MorphAnalysis>,
}

impl<'a> ResolvedNominalModifierSlot<'a> {
    pub fn structural(&self) -> &NominalModifierSlot<'a> {
        &self.structural
    }

    pub fn analyses(&self) -> &[crate::morph::MorphAnalysis] {
        &self.analyses
    }
}

/// A head slot whose surviving morphology contains at least one reading that
/// can inhabit the nominal-head role.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedNominalHeadSlot<'a> {
    structural: NominalHeadSlot<'a>,
    analyses: Vec<crate::morph::MorphAnalysis>,
}

impl<'a> ResolvedNominalHeadSlot<'a> {
    pub fn structural(&self) -> &NominalHeadSlot<'a> {
        &self.structural
    }

    pub fn analyses(&self) -> &[crate::morph::MorphAnalysis] {
        &self.analyses
    }
}

/// Capability proving that every structural nominal-group role has at least
/// one compatible surviving morphological reading.
///
/// There is deliberately no public constructor: obtain this value through
/// [`resolve_nominal_group_roles`].
///
/// ```compile_fail
/// use orthos::syntax::{ResolvedNominalGroupCandidate, NominalGroupCandidate};
///
/// fn forge<'a>(group: NominalGroupCandidate<'a>) {
///     let _ = ResolvedNominalGroupCandidate {
///         structural: group,
///         modifiers: Vec::new(),
///         head: panic!(),
///     };
/// }
/// ```
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedNominalGroupCandidate<'a> {
    structural: NominalGroupCandidate<'a>,
    modifiers: Vec<ResolvedNominalModifierSlot<'a>>,
    head: ResolvedNominalHeadSlot<'a>,
}

impl<'a> ResolvedNominalGroupCandidate<'a> {
    pub fn structural(&self) -> &NominalGroupCandidate<'a> {
        &self.structural
    }

    pub fn modifiers(&self) -> &[ResolvedNominalModifierSlot<'a>] {
        &self.modifiers
    }

    pub fn head(&self) -> &ResolvedNominalHeadSlot<'a> {
        &self.head
    }
}

pub fn resolve_nominal_group_roles<'a>(
    group: NominalGroupCandidate<'a>,
    analyses_for_token: &impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
) -> Option<ResolvedNominalGroupCandidate<'a>> {
    let head_analyses = project_nominal_head_analyses(&analyses_for_token(
        group.head.token_index.get(),
    ));
    if head_analyses.is_empty() {
        return None;
    }

    let mut modifiers = Vec::with_capacity(group.modifiers.len());
    for modifier in &group.modifiers {
        let analyses = project_nominal_modifier_analyses(&analyses_for_token(
            modifier.token_index.get(),
        ));
        if analyses.is_empty() {
            return None;
        }
        modifiers.push(ResolvedNominalModifierSlot {
            structural: modifier.clone(),
            analyses,
        });
    }

    Some(ResolvedNominalGroupCandidate {
        head: ResolvedNominalHeadSlot {
            structural: group.head.clone(),
            analyses: head_analyses,
        },
        structural: group,
        modifiers,
    })
}

pub fn project_nominal_modifier_analyses(
    analyses: &[crate::morph::MorphAnalysis],
) -> Vec<crate::morph::MorphAnalysis> {
    analyses
        .iter()
        .filter(|analysis| {
            matches!(
                analysis.pos,
                crate::morph::PartOfSpeech::Adjective
                    | crate::morph::PartOfSpeech::Participle
                    | crate::morph::PartOfSpeech::Numeral
            )
        })
        .cloned()
        .collect()
}
