#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AdjectiveGovernmentSeedError {
    pub line: usize,
    pub message: String,
}

impl AdjectiveGovernmentSeedError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for AdjectiveGovernmentSeedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "adjective government seed line {}: {}",
            self.line, self.message
        )
    }
}

impl std::error::Error for AdjectiveGovernmentSeedError {}

#[derive(Debug, Clone, Default)]
pub struct AdjectiveGovernmentRegistry {
    entries_by_lemma: HashMap<String, Vec<AdjectiveGovernment>>,
}

impl AdjectiveGovernmentRegistry {
    pub fn russian_seed() -> Self {
        Self::parse_seed_tsv(include_str!(
            "../../../data/grammar/adjective_government.seed.tsv"
        ))
        .expect("built-in adjective government seed must be valid")
    }

    pub fn parse_seed_tsv(content: &str) -> Result<Self, AdjectiveGovernmentSeedError> {
        let mut registry = Self::default();
        let mut seen = BTreeSet::new();
        for (index, raw_line) in content.lines().enumerate() {
            let line_number = index + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let entry = parse_adjective_government_seed_line(line_number, raw_line)?;
            let key = entry.key();
            if !seen.insert(key.clone()) {
                return Err(AdjectiveGovernmentSeedError::new(
                    line_number,
                    format!("duplicate adjective-government frame `{}`", key.display_key()),
                ));
            }
            registry.insert(entry);
        }
        Ok(registry)
    }

    pub fn insert(&mut self, government: AdjectiveGovernment) {
        self.entries_by_lemma
            .entry(government.lemma().to_owned())
            .or_default()
            .push(government);
    }

    pub fn lookup(&self, lemma: &str) -> &[AdjectiveGovernment] {
        self.entries_by_lemma
            .get(&morph_lookup_key(lemma))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn entries(&self) -> Vec<&AdjectiveGovernment> {
        let mut entries = self
            .entries_by_lemma
            .values()
            .flat_map(|items| items.iter())
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| entry.lemma());
        entries
    }

    pub fn len(&self) -> usize {
        self.entries_by_lemma.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.entries_by_lemma.is_empty()
    }
}

pub fn adjective_government_allows_nominal_complement(
    adjective_analyses: &[MorphAnalysis],
    nominal_analyses: &[MorphAnalysis],
) -> bool {
    static REGISTRY: std::sync::OnceLock<AdjectiveGovernmentRegistry> =
        std::sync::OnceLock::new();
    let registry = REGISTRY.get_or_init(AdjectiveGovernmentRegistry::russian_seed);

    adjective_analyses.iter().any(|adjective| {
        if adjective.pos != PartOfSpeech::Adjective {
            return false;
        }
        registry.lookup(&adjective.lemma).iter().any(|entry| {
            entry.complement_kind() == AdjectiveGovernmentComplementKind::DirectObject
                && nominal_analyses.iter().any(|nominal| {
                    nominal.pos == PartOfSpeech::Noun
                        && nominal.features.case.is_some_and(|case| entry.allows_case(case))
                })
        })
    })
}
