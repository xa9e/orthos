#[derive(Debug, Clone, Eq, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct DistributivePeriod {
    pub determiner_lemma: String,
    pub period_lemma: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<SourceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl DistributivePeriod {
    pub fn new(determiner_lemma: impl Into<String>, period_lemma: impl Into<String>) -> Self {
        Self {
            determiner_lemma: morph_lookup_key(&determiner_lemma.into()),
            period_lemma: morph_lookup_key(&period_lemma.into()),
            source_id: None,
            note: None,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DistributivePeriodSeedError {
    pub line: usize,
    pub message: String,
}

impl DistributivePeriodSeedError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for DistributivePeriodSeedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "distributive period seed line {}: {}",
            self.line, self.message
        )
    }
}

impl std::error::Error for DistributivePeriodSeedError {}

#[derive(Debug, Clone, Default)]
pub struct DistributivePeriodRegistry {
    entries: HashMap<(String, String), DistributivePeriod>,
}

impl DistributivePeriodRegistry {
    pub fn russian_seed() -> Self {
        Self::parse_seed_tsv(include_str!(
            "../../../data/grammar/distributive_periods.seed.tsv"
        ))
        .expect("built-in distributive-period seed must be valid")
    }

    pub fn parse_seed_tsv(content: &str) -> Result<Self, DistributivePeriodSeedError> {
        let mut registry = Self::default();
        for (index, raw_line) in content.lines().enumerate() {
            let line_number = index + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let entry = parse_distributive_period_seed_line(line_number, raw_line)?;
            let key = (entry.determiner_lemma.clone(), entry.period_lemma.clone());
            if registry.entries.insert(key, entry).is_some() {
                return Err(DistributivePeriodSeedError::new(
                    line_number,
                    "duplicate determiner/period pair",
                ));
            }
        }
        Ok(registry)
    }

    pub fn lookup(&self, determiner_lemma: &str, period_lemma: &str) -> Option<&DistributivePeriod> {
        self.entries.get(&(
            morph_lookup_key(determiner_lemma),
            morph_lookup_key(period_lemma),
        ))
    }

    pub fn entries(&self) -> Vec<&DistributivePeriod> {
        let mut entries = self.entries.values().collect::<Vec<_>>();
        entries.sort_by(|left, right| {
            (left.determiner_lemma.as_str(), left.period_lemma.as_str())
                .cmp(&(right.determiner_lemma.as_str(), right.period_lemma.as_str()))
        });
        entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub fn distributive_period_allows_number_mismatch(
    modifier_analyses: &[MorphAnalysis],
    nominal_analyses: &[MorphAnalysis],
) -> bool {
    static REGISTRY: std::sync::OnceLock<DistributivePeriodRegistry> =
        std::sync::OnceLock::new();
    let registry = REGISTRY.get_or_init(DistributivePeriodRegistry::russian_seed);

    modifier_analyses.iter().any(|modifier| {
        modifier.pos == PartOfSpeech::Adjective
            && modifier.features.number == Some(Number::Plural)
            && matches!(
                modifier.features.case,
                Some(Case::Nominative | Case::Accusative)
            )
            && nominal_analyses.iter().any(|nominal| {
                nominal.pos == PartOfSpeech::Noun
                    && nominal.features.number == Some(Number::Singular)
                    && matches!(
                        nominal.features.case,
                        Some(Case::Nominative | Case::Accusative)
                    )
                    && registry.lookup(&modifier.lemma, &nominal.lemma).is_some()
            })
    })
}

fn parse_distributive_period_seed_line(
    line_number: usize,
    line: &str,
) -> Result<DistributivePeriod, DistributivePeriodSeedError> {
    let columns = line.split('\t').collect::<Vec<_>>();
    if columns.len() != 4 {
        return Err(DistributivePeriodSeedError::new(
            line_number,
            format!("expected 4 tab-separated columns, got {}", columns.len()),
        ));
    }
    let determiner = required_distributive_period_column(line_number, columns[0], "determiner")?;
    let period = required_distributive_period_column(line_number, columns[1], "period")?;
    let source_id = required_distributive_period_column(line_number, columns[2], "source_id")?;
    let note = required_distributive_period_column(line_number, columns[3], "note")?;
    let mut entry = DistributivePeriod::new(determiner, period);
    entry.source_id = Some(SourceId::new(source_id));
    entry.note = Some(note.to_owned());
    Ok(entry)
}

fn required_distributive_period_column<'a>(
    line_number: usize,
    value: &'a str,
    name: &str,
) -> Result<&'a str, DistributivePeriodSeedError> {
    let value = value.trim();
    if value.is_empty() {
        Err(DistributivePeriodSeedError::new(
            line_number,
            format!("empty {name} column"),
        ))
    } else {
        Ok(value)
    }
}
