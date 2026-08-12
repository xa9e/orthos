#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdjectiveGovernmentComplementKind {
    DirectObject,
    PrepositionalObject,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
enum AdjectiveGovernmentComplement {
    DirectObject,
    PrepositionalObject(String),
}

impl AdjectiveGovernmentComplement {
    fn new(
        kind: AdjectiveGovernmentComplementKind,
        preposition: Option<&str>,
    ) -> Option<Self> {
        match kind {
            AdjectiveGovernmentComplementKind::DirectObject if preposition.is_none() => {
                Some(Self::DirectObject)
            }
            AdjectiveGovernmentComplementKind::DirectObject => None,
            AdjectiveGovernmentComplementKind::PrepositionalObject => {
                let preposition = morph_lookup_key(preposition?);
                (!preposition.is_empty()).then_some(Self::PrepositionalObject(preposition))
            }
        }
    }

    fn kind(&self) -> AdjectiveGovernmentComplementKind {
        match self {
            Self::DirectObject => AdjectiveGovernmentComplementKind::DirectObject,
            Self::PrepositionalObject(_) => AdjectiveGovernmentComplementKind::PrepositionalObject,
        }
    }

    fn preposition(&self) -> Option<&str> {
        match self {
            Self::DirectObject => None,
            Self::PrepositionalObject(preposition) => Some(preposition),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct AdjectiveGovernmentKey {
    lemma: String,
    complement: AdjectiveGovernmentComplement,
}

impl AdjectiveGovernmentKey {
    pub fn new(
        lemma: impl Into<String>,
        complement_kind: AdjectiveGovernmentComplementKind,
        preposition: Option<&str>,
    ) -> Option<Self> {
        let lemma = morph_lookup_key(&lemma.into());
        if lemma.is_empty() {
            return None;
        }
        Some(Self {
            lemma,
            complement: AdjectiveGovernmentComplement::new(complement_kind, preposition)?,
        })
    }

    pub fn lemma(&self) -> &str {
        &self.lemma
    }

    pub fn complement_kind(&self) -> AdjectiveGovernmentComplementKind {
        self.complement.kind()
    }

    pub fn preposition(&self) -> Option<&str> {
        self.complement.preposition()
    }

    pub fn display_key(&self) -> String {
        match self.preposition() {
            Some(preposition) => format!(
                "{}:{:?}:{}",
                self.lemma,
                self.complement_kind(),
                preposition
            ),
            None => format!("{}:{:?}", self.lemma, self.complement_kind()),
        }
    }
}

/// Validated case valency for an adjective lemma.
///
/// A value always has a non-empty normalized lemma, a non-empty case set, and
/// one algebraic complement shape. Direct frames contain no preposition;
/// prepositional frames always contain a non-empty normalized preposition.
/// Fields are private and the trusted type is not deserializable.
///
/// ```compile_fail
/// use orthos::{AdjectiveGovernment, Case};
/// use std::collections::BTreeSet;
///
/// let _forged = AdjectiveGovernment {
///     lemma: "рад".into(),
///     allowed_cases: BTreeSet::<Case>::new(),
///     source_id: None,
///     note: None,
/// };
/// ```
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AdjectiveGovernment {
    lemma: String,
    complement: AdjectiveGovernmentComplement,
    allowed_cases: BTreeSet<Case>,
    source_id: Option<SourceId>,
    note: Option<String>,
}

impl AdjectiveGovernment {
    pub fn new(
        lemma: impl Into<String>,
        cases: impl IntoIterator<Item = Case>,
    ) -> Option<Self> {
        Self::new_checked(
            lemma,
            AdjectiveGovernmentComplement::DirectObject,
            cases,
        )
    }

    pub fn new_prepositional(
        lemma: impl Into<String>,
        preposition: impl Into<String>,
        cases: impl IntoIterator<Item = Case>,
    ) -> Option<Self> {
        let preposition = preposition.into();
        Self::new_checked(
            lemma,
            AdjectiveGovernmentComplement::new(
                AdjectiveGovernmentComplementKind::PrepositionalObject,
                Some(&preposition),
            )?,
            cases,
        )
    }

    fn new_checked(
        lemma: impl Into<String>,
        complement: AdjectiveGovernmentComplement,
        cases: impl IntoIterator<Item = Case>,
    ) -> Option<Self> {
        let lemma = morph_lookup_key(&lemma.into());
        let allowed_cases = cases.into_iter().collect::<BTreeSet<_>>();
        if lemma.is_empty() || allowed_cases.is_empty() {
            return None;
        }
        Some(Self {
            lemma,
            complement,
            allowed_cases,
            source_id: None,
            note: None,
        })
    }

    pub fn lemma(&self) -> &str {
        &self.lemma
    }

    pub fn complement_kind(&self) -> AdjectiveGovernmentComplementKind {
        self.complement.kind()
    }

    pub fn preposition(&self) -> Option<&str> {
        self.complement.preposition()
    }

    pub fn key(&self) -> AdjectiveGovernmentKey {
        AdjectiveGovernmentKey {
            lemma: self.lemma.clone(),
            complement: self.complement.clone(),
        }
    }

    pub fn allowed_cases(&self) -> &BTreeSet<Case> {
        &self.allowed_cases
    }

    pub fn source_id(&self) -> Option<&SourceId> {
        self.source_id.as_ref()
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn allows_case(&self, case: Case) -> bool {
        self.allowed_cases.contains(&case)
            || (case == Case::Partitive && self.allowed_cases.contains(&Case::Genitive))
            || (case == Case::Locative && self.allowed_cases.contains(&Case::Prepositional))
    }
}
