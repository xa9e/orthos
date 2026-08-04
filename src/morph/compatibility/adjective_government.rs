#[derive(Debug, Clone, Eq, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct AdjectiveGovernment {
    pub lemma: String,
    pub allowed_cases: BTreeSet<Case>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<SourceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl AdjectiveGovernment {
    pub fn new(lemma: impl Into<String>, cases: impl IntoIterator<Item = Case>) -> Self {
        Self {
            lemma: morph_lookup_key(&lemma.into()),
            allowed_cases: cases.into_iter().collect(),
            source_id: None,
            note: None,
        }
    }

    pub fn allows_case(&self, case: Case) -> bool {
        self.allowed_cases.contains(&case)
            || (case == Case::Partitive && self.allowed_cases.contains(&Case::Genitive))
            || (case == Case::Locative && self.allowed_cases.contains(&Case::Prepositional))
    }
}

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
            if !seen.insert(entry.lemma.clone()) {
                return Err(AdjectiveGovernmentSeedError::new(
                    line_number,
                    "duplicate adjective lemma",
                ));
            }
            registry.insert(entry);
        }
        Ok(registry)
    }

    pub fn insert(&mut self, government: AdjectiveGovernment) {
        self.entries_by_lemma
            .entry(government.lemma.clone())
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
        entries.sort_by_key(|entry| entry.lemma.as_str());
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
            nominal_analyses.iter().any(|nominal| {
                nominal.pos == PartOfSpeech::Noun
                    && nominal.features.case.is_some_and(|case| entry.allows_case(case))
            })
        })
    })
}

fn parse_adjective_government_seed_line(
    line_number: usize,
    line: &str,
) -> Result<AdjectiveGovernment, AdjectiveGovernmentSeedError> {
    let columns = line.split('\t').collect::<Vec<_>>();
    if columns.len() != 4 {
        return Err(AdjectiveGovernmentSeedError::new(
            line_number,
            format!("expected 4 tab-separated columns, got {}", columns.len()),
        ));
    }
    let lemma = required_adjective_government_column(line_number, columns[0], "lemma")?;
    let cases = parse_adjective_government_cases(line_number, columns[1])?;
    let source_id = required_adjective_government_column(line_number, columns[2], "source_id")?;
    let note = required_adjective_government_column(line_number, columns[3], "note")?;

    let mut government = AdjectiveGovernment::new(lemma, cases);
    government.source_id = Some(SourceId::new(source_id));
    government.note = Some(note.to_owned());
    Ok(government)
}

fn parse_adjective_government_cases(
    line_number: usize,
    raw: &str,
) -> Result<BTreeSet<Case>, AdjectiveGovernmentSeedError> {
    let mut cases = BTreeSet::new();
    for value in raw.split('|').map(str::trim).filter(|value| !value.is_empty()) {
        let Some(case) = Case::parse(value) else {
            return Err(AdjectiveGovernmentSeedError::new(
                line_number,
                format!("unknown case {value:?}"),
            ));
        };
        cases.insert(case);
    }
    if cases.is_empty() {
        return Err(AdjectiveGovernmentSeedError::new(
            line_number,
            "empty cases column",
        ));
    }
    Ok(cases)
}

fn required_adjective_government_column<'a>(
    line_number: usize,
    value: &'a str,
    name: &str,
) -> Result<&'a str, AdjectiveGovernmentSeedError> {
    let value = value.trim();
    if value.is_empty() {
        Err(AdjectiveGovernmentSeedError::new(
            line_number,
            format!("empty {name} column"),
        ))
    } else {
        Ok(value)
    }
}
