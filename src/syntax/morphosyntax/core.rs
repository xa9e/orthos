#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MorphosyntacticRelationKind {
    AttributiveAgreement,
    PostpositiveParticipleAgreement,
    RelativePronounAntecedentAgreement,
    SubjectPredicateAgreement,
    QuantifiedSubjectPredicateAgreement,
    PrepositionCaseGovernment,
    NumeralCaseNumberGovernment,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MorphosyntacticRole {
    Modifier,
    Head,
    Antecedent,
    RelativePronoun,
    Subject,
    Predicate,
    CaseGovernor,
    GovernedNominal,
    Quantifier,
    QuantifiedHead,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MorphosyntacticTerm<'a> {
    pub token_index: crate::analysis::TokenIndex,
    pub token: Token<'a>,
    pub role: MorphosyntacticRole,
    pub analyses: Vec<crate::morph::MorphAnalysis>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MorphosyntacticConstraint {
    Agreement(crate::morph::AgreementCheck),
    Government(crate::morph::GovernmentCheck),
    Quantity(crate::morph::QuantityAgreementCheck),
    Unknown { reason: String },
}

impl MorphosyntacticConstraint {
    pub fn compatibility(&self) -> crate::morph::MorphCompatibility {
        match self {
            Self::Agreement(check) => check.compatibility,
            Self::Government(check) => check.compatibility,
            Self::Quantity(check) => check.compatibility,
            Self::Unknown { .. } => crate::morph::MorphCompatibility::Unknown,
        }
    }

    pub fn is_confident_rejection(&self) -> bool {
        match self {
            Self::Agreement(check) => check.is_confident_rejection(),
            Self::Government(check) => check.is_confident_rejection(),
            Self::Quantity(check) => check.is_confident_rejection(),
            Self::Unknown { .. } => false,
        }
    }

    pub fn explanation_label(&self) -> &'static str {
        match self {
            Self::Agreement(check) if check.is_confident_rejection() => "agreement-conflict",
            Self::Agreement(_) => "agreement",
            Self::Government(check) if check.is_confident_rejection() => "government-conflict",
            Self::Government(_) => "government",
            Self::Quantity(check) if check.is_confident_rejection() => "quantity-conflict",
            Self::Quantity(_) => "quantity",
            Self::Unknown { .. } => "unknown",
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MorphosyntacticRelation<'a> {
    pub kind: MorphosyntacticRelationKind,
    pub governor: MorphosyntacticTerm<'a>,
    pub dependent: MorphosyntacticTerm<'a>,
    pub span: Span,
    pub confidence: SyntaxConfidence,
    pub blockers: Vec<SyntaxRelationBlocker>,
    pub constraint: MorphosyntacticConstraint,
}

impl<'a> MorphosyntacticRelation<'a> {
    pub fn is_actionable(&self) -> bool {
        self.confidence.is_actionable() && self.blockers.is_empty()
    }

    pub fn is_confident_rejection(&self) -> bool {
        self.is_actionable() && self.constraint.is_confident_rejection()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MorphosyntaxDocument<'a> {
    tokens: Vec<Token<'a>>,
    relations: Vec<MorphosyntacticRelation<'a>>,
}

impl<'a> MorphosyntaxDocument<'a> {
    pub fn new(text: &'a str, morph: &dyn crate::morph::MorphAnalyzer) -> Self {
        let tokens = tokenize(text);
        Self::from_tokens(&tokens, morph)
    }

    pub fn from_tokens(tokens: &[Token<'a>], morph: &dyn crate::morph::MorphAnalyzer) -> Self {
        Self::from_tokens_with_preposition_registry(tokens, morph, &SYNTAX_PREPOSITION_GOVERNMENT)
    }

    pub fn from_tokens_with_analyses(
        tokens: &[Token<'a>],
        analyses_for_token: impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    ) -> Self {
        Self::from_tokens_with_analyses_and_surface_analyses(
            tokens,
            analyses_for_token,
            |_| Vec::new(),
        )
    }

    pub fn from_tokens_with_analyses_and_surface_analyses(
        tokens: &[Token<'a>],
        analyses_for_token: impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
        analyses_for_surface: impl Fn(&str) -> Vec<crate::morph::MorphAnalysis>,
    ) -> Self {
        Self::from_tokens_with_preposition_registry_and_analyses_and_surface_analyses(
            tokens,
            &SYNTAX_PREPOSITION_GOVERNMENT,
            analyses_for_token,
            analyses_for_surface,
        )
    }

    pub fn from_tokens_with_preposition_registry(
        tokens: &[Token<'a>],
        morph: &dyn crate::morph::MorphAnalyzer,
        preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
    ) -> Self {
        Self::from_tokens_with_preposition_registry_and_analyses_and_surface_analyses(
            tokens,
            preposition_registry,
            |token_index| morph.analyze(tokens[token_index].text),
            |surface| morph.analyze(surface),
        )
    }

    pub fn from_tokens_with_preposition_registry_and_analyses(
        tokens: &[Token<'a>],
        preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
        analyses_for_token: impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
    ) -> Self {
        Self::from_tokens_with_preposition_registry_and_analyses_and_surface_analyses(
            tokens,
            preposition_registry,
            analyses_for_token,
            |_| Vec::new(),
        )
    }

    pub fn from_tokens_with_preposition_registry_and_analyses_and_surface_analyses(
        tokens: &[Token<'a>],
        preposition_registry: &crate::morph::PrepositionGovernmentRegistry,
        analyses_for_token: impl Fn(usize) -> Vec<crate::morph::MorphAnalysis>,
        analyses_for_surface: impl Fn(&str) -> Vec<crate::morph::MorphAnalysis>,
    ) -> Self {
        let mut subject_relations = subject_predicate_relations(tokens, &analyses_for_token);
        // The disambiguator can discard the nominal reading of a
        // homonymous adverb before a preposition-like proper name is
        // recognized. Recheck this competing role against surface readings
        // before the inferred subject is used by downstream fact builders.
        subject_relations.retain(|relation| {
            !subject_candidate_has_prepositional_homonym(
                tokens, relation.governor.token_index.get(), relation.dependent.token_index.get(),
                &relation.governor.analyses,
                &|index| analyses_for_surface(tokens[index].text),
            )
        });
        let mut attributive = attributive_relations(tokens, &analyses_for_token, preposition_registry);
        attributive.extend(postposed_subject_case_locked_attributive_relations(
            tokens,
            &subject_relations,
            &analyses_for_token,
        ));

        let mut relations = Vec::new();
        relations.extend(attributive);
        relations.extend(postpositive_participle_relations(tokens, &analyses_for_token));
        relations.extend(expanded_prepositive_participle_relations(tokens, &analyses_for_token));
        relations.extend(relative_pronoun_antecedent_relations(tokens, &analyses_for_token));
        relations.extend(subject_relations);
        relations.extend(quantified_indeclinable_subject_predicate_relations(
            tokens,
            &analyses_for_token,
        ));
        relations.extend(preposition_government_relations(
            tokens,
            &analyses_for_token,
            preposition_registry,
        ));
        relations.extend(numeral_government_relations(
            tokens,
            &analyses_for_token,
            &analyses_for_surface,
        ));
        dedup_relations(&mut relations);
        Self {
            tokens: tokens.to_vec(),
            relations,
        }
    }

    pub fn tokens(&self) -> &[Token<'a>] {
        &self.tokens
    }

    pub fn relations(&self) -> &[MorphosyntacticRelation<'a>] {
        &self.relations
    }

    pub fn conflicts(&self) -> impl Iterator<Item = &MorphosyntacticRelation<'a>> {
        self.relations.iter().filter(|relation| relation.is_confident_rejection())
    }

    pub fn relations_by_kind(
        &self,
        kind: MorphosyntacticRelationKind,
    ) -> impl Iterator<Item = &MorphosyntacticRelation<'a>> {
        self.relations.iter().filter(move |relation| relation.kind == kind)
    }
}
