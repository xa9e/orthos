#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageModelDebugSnapshot {
    pub verb_government: VerbGovernmentInventoryDebug,
    pub adjective_government: AdjectiveGovernmentInventoryDebug,
    pub distributive_periods: DistributivePeriodInventoryDebug,
    pub partitive_quantifiers: PartitiveQuantifierInventoryDebug,
}

impl LanguageModelDebugSnapshot {
    fn from_options(options: &DebugOptions) -> Self {
        let registry = crate::morph::VerbGovernmentRegistry::russian_seed();
        let fixtures = crate::morph::VerbGovernmentFixtureSet::russian_seed();
        let false_positives = crate::morph::VerbGovernmentFalsePositiveFixtureSet::russian_seed();
        let entries_without_fixture = registry
            .entries()
            .into_iter()
            .map(crate::morph::VerbGovernmentKey::from_government)
            .filter(|key| !fixtures.contains_key(key))
            .take(options.limits.max_language_model_entries)
            .collect::<Vec<_>>();
        let entries = registry
            .entries()
            .into_iter()
            .take(options.limits.max_language_model_entries)
            .cloned()
            .collect::<Vec<_>>();
        let adjective_registry = crate::morph::AdjectiveGovernmentRegistry::russian_seed();
        let distributive_registry = crate::morph::DistributivePeriodRegistry::russian_seed();
        let partitive_registry = crate::morph::PartitiveQuantifierRegistry::russian_seed();
        Self {
            verb_government: VerbGovernmentInventoryDebug {
                entry_count: registry.len(),
                fixture_count: fixtures.len(),
                false_positive_fixture_count: false_positives.len(),
                entries_without_fixture,
                entries,
            },
            adjective_government: AdjectiveGovernmentInventoryDebug {
                entry_count: adjective_registry.len(),
                entries: adjective_registry
                    .entries()
                    .into_iter()
                    .take(options.limits.max_language_model_entries)
                    .map(AdjectiveGovernmentDebugEntry::from)
                    .collect(),
            },
            distributive_periods: DistributivePeriodInventoryDebug {
                entry_count: distributive_registry.len(),
                entries: distributive_registry
                    .entries()
                    .into_iter()
                    .take(options.limits.max_language_model_entries)
                    .cloned()
                    .collect(),
            },
            partitive_quantifiers: PartitiveQuantifierInventoryDebug {
                entry_count: partitive_registry.len(),
                entries: partitive_registry
                    .entries()
                    .into_iter()
                    .take(options.limits.max_language_model_entries)
                    .cloned()
                    .collect(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerbGovernmentInventoryDebug {
    pub entry_count: usize,
    pub fixture_count: usize,
    pub false_positive_fixture_count: usize,
    pub entries_without_fixture: Vec<crate::morph::VerbGovernmentKey>,
    pub entries: Vec<crate::morph::VerbGovernment>,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdjectiveGovernmentDebugEntry {
    pub lemma: String,
    pub complement_kind: crate::morph::AdjectiveGovernmentComplementKind,
    pub preposition: Option<String>,
    pub allowed_cases: std::collections::BTreeSet<crate::morph::Case>,
    pub source_id: Option<crate::morph::SourceId>,
    pub note: Option<String>,
}

impl From<&crate::morph::AdjectiveGovernment> for AdjectiveGovernmentDebugEntry {
    fn from(entry: &crate::morph::AdjectiveGovernment) -> Self {
        Self {
            lemma: entry.lemma().to_owned(),
            complement_kind: entry.complement_kind(),
            preposition: entry.preposition().map(str::to_owned),
            allowed_cases: entry.allowed_cases().clone(),
            source_id: entry.source_id().cloned(),
            note: entry.note().map(str::to_owned),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdjectiveGovernmentInventoryDebug {
    pub entry_count: usize,
    pub entries: Vec<AdjectiveGovernmentDebugEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributivePeriodInventoryDebug {
    pub entry_count: usize,
    pub entries: Vec<crate::morph::DistributivePeriod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitiveQuantifierInventoryDebug {
    pub entry_count: usize,
    pub entries: Vec<crate::morph::PartitiveQuantifier>,
}
