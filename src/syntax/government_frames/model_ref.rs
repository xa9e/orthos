#[derive(Debug, Clone, Eq, PartialEq)]
pub enum GovernmentFrameModelRef {
    Verb {
        lemma: String,
        complement_kind: crate::morph::VerbGovernmentComplementKind,
        preposition: Option<String>,
        source_id: Option<crate::morph::SourceId>,
        note: Option<String>,
    },
    Adjective {
        lemma: String,
        complement_kind: crate::morph::AdjectiveGovernmentComplementKind,
        preposition: Option<String>,
        source_id: Option<crate::morph::SourceId>,
        note: Option<String>,
    },
}

impl GovernmentFrameModelRef {
    pub fn from_verb_government(entry: &crate::morph::VerbGovernment) -> Self {
        Self::Verb {
            lemma: entry.lemma.clone(),
            complement_kind: entry.complement_kind,
            preposition: entry.preposition.clone(),
            source_id: entry.source_id.clone(),
            note: entry.note.clone(),
        }
    }

    pub fn from_adjective_government(entry: &crate::morph::AdjectiveGovernment) -> Self {
        Self::Adjective {
            lemma: entry.lemma().to_owned(),
            complement_kind: entry.complement_kind(),
            preposition: entry.preposition().map(str::to_owned),
            source_id: entry.source_id().cloned(),
            note: entry.note().map(str::to_owned),
        }
    }

    pub fn lemma(&self) -> &str {
        match self {
            Self::Verb { lemma, .. } | Self::Adjective { lemma, .. } => lemma,
        }
    }

    pub fn complement_kind(&self) -> Option<crate::morph::VerbGovernmentComplementKind> {
        match self {
            Self::Verb {
                complement_kind, ..
            } => Some(*complement_kind),
            Self::Adjective { .. } => None,
        }
    }

    pub fn preposition(&self) -> Option<&str> {
        match self {
            Self::Verb { preposition, .. } | Self::Adjective { preposition, .. } => {
                preposition.as_deref()
            }
        }
    }

    pub fn adjective_complement_kind(
        &self,
    ) -> Option<crate::morph::AdjectiveGovernmentComplementKind> {
        match self {
            Self::Adjective {
                complement_kind, ..
            } => Some(*complement_kind),
            Self::Verb { .. } => None,
        }
    }

    pub fn source_id(&self) -> Option<&crate::morph::SourceId> {
        match self {
            Self::Verb { source_id, .. } | Self::Adjective { source_id, .. } => source_id.as_ref(),
        }
    }

    pub fn note(&self) -> Option<&str> {
        match self {
            Self::Verb { note, .. } | Self::Adjective { note, .. } => note.as_deref(),
        }
    }
}
