#[derive(Debug, Clone, Eq, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct PartitiveQuantifier {
    pub lemma: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<SourceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl PartitiveQuantifier {
    pub fn new(lemma: impl Into<String>) -> Self {
        Self {
            lemma: morph_lookup_key(&lemma.into()),
            source_id: None,
            note: None,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PartitiveQuantifierSeedError {
    pub line: usize,
    pub message: String,
}

impl PartitiveQuantifierSeedError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for PartitiveQuantifierSeedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "partitive quantifier seed line {}: {}",
            self.line, self.message
        )
    }
}

impl std::error::Error for PartitiveQuantifierSeedError {}

#[derive(Debug, Clone, Default)]
pub struct PartitiveQuantifierRegistry {
    entries: HashMap<String, PartitiveQuantifier>,
}

impl PartitiveQuantifierRegistry {
    pub fn russian_seed() -> Self {
        Self::parse_seed_tsv(include_str!(
            "../../../data/grammar/partitive_quantifiers.seed.tsv"
        ))
        .expect("built-in partitive-quantifier seed must be valid")
    }

    pub fn parse_seed_tsv(content: &str) -> Result<Self, PartitiveQuantifierSeedError> {
        let mut registry = Self::default();
        for (index, raw_line) in content.lines().enumerate() {
            let line_number = index + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let entry = parse_partitive_quantifier_seed_line(line_number, raw_line)?;
            if registry.entries.insert(entry.lemma.clone(), entry).is_some() {
                return Err(PartitiveQuantifierSeedError::new(
                    line_number,
                    "duplicate quantifier lemma",
                ));
            }
        }
        Ok(registry)
    }

    pub fn lookup(&self, lemma: &str) -> Option<&PartitiveQuantifier> {
        self.entries.get(&morph_lookup_key(lemma))
    }

    pub fn entries(&self) -> Vec<&PartitiveQuantifier> {
        let mut entries = self.entries.values().collect::<Vec<_>>();
        entries.sort_by(|left, right| left.lemma.cmp(&right.lemma));
        entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub fn partitive_quantifier_allows_preposed_dependent(
    dependent_analyses: &[MorphAnalysis],
    quantifier_analyses: &[MorphAnalysis],
) -> bool {
    static REGISTRY: std::sync::OnceLock<PartitiveQuantifierRegistry> =
        std::sync::OnceLock::new();
    let registry = REGISTRY.get_or_init(PartitiveQuantifierRegistry::russian_seed);

    dependent_analyses.iter().any(|dependent| {
        dependent.pos == PartOfSpeech::Adjective
            && dependent.features.number == Some(Number::Plural)
            && dependent.features.case == Some(Case::Genitive)
            && quantifier_analyses.iter().any(|quantifier| {
                quantifier.pos == PartOfSpeech::Noun
                    && quantifier.features.number == Some(Number::Singular)
                    && matches!(
                        quantifier.features.case,
                        Some(Case::Nominative | Case::Accusative)
                    )
                    && registry.lookup(&quantifier.lemma).is_some()
            })
    })
}

fn parse_partitive_quantifier_seed_line(
    line_number: usize,
    line: &str,
) -> Result<PartitiveQuantifier, PartitiveQuantifierSeedError> {
    let columns = line.split('\t').collect::<Vec<_>>();
    if columns.len() != 3 {
        return Err(PartitiveQuantifierSeedError::new(
            line_number,
            format!("expected 3 tab-separated columns, got {}", columns.len()),
        ));
    }
    let lemma = required_partitive_quantifier_column(line_number, columns[0], "lemma")?;
    let source_id = required_partitive_quantifier_column(line_number, columns[1], "source_id")?;
    let note = required_partitive_quantifier_column(line_number, columns[2], "note")?;
    let mut entry = PartitiveQuantifier::new(lemma);
    entry.source_id = Some(SourceId::new(source_id));
    entry.note = Some(note.to_owned());
    Ok(entry)
}

fn required_partitive_quantifier_column<'a>(
    line_number: usize,
    value: &'a str,
    name: &str,
) -> Result<&'a str, PartitiveQuantifierSeedError> {
    let value = value.trim();
    if value.is_empty() {
        Err(PartitiveQuantifierSeedError::new(
            line_number,
            format!("empty {name} column"),
        ))
    } else {
        Ok(value)
    }
}
