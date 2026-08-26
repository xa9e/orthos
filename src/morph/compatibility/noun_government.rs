#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NounGovernmentComplementKind {
    DirectObject,
    PrepositionalObject,
}

impl NounGovernmentComplementKind {
    fn parse(raw: &str) -> Option<Self> {
        Some(match raw.trim() {
            "direct_object" => Self::DirectObject,
            "prepositional_object" => Self::PrepositionalObject,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NounGovernment {
    pub lemma: String,
    pub complement_kind: NounGovernmentComplementKind,
    pub preposition: Option<String>,
    pub allowed_cases: BTreeSet<Case>,
    pub source_id: Option<SourceId>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct NounGovernmentRegistry {
    entries_by_lemma: HashMap<String, Vec<NounGovernment>>,
}

impl NounGovernmentRegistry {
    pub fn russian_seed() -> Self {
        Self::parse_seed_tsv(include_str!("../../../data/grammar/noun_government.seed.tsv"))
            .expect("built-in noun government seed must be valid")
    }

    pub fn parse_seed_tsv(content: &str) -> Result<Self, String> {
        let mut registry = Self::default();
        let mut seen = BTreeSet::new();
        for (index, raw_line) in content.lines().enumerate() {
            let line_number = index + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let columns = raw_line.split('\t').collect::<Vec<_>>();
            if columns.len() != 6 {
                return Err(format!(
                    "noun government seed line {line_number}: expected 6 tab-separated columns, got {}",
                    columns.len()
                ));
            }
            let lemma = morph_lookup_key(columns[0].trim());
            let Some(complement_kind) = NounGovernmentComplementKind::parse(columns[1]) else {
                return Err(format!(
                    "noun government seed line {line_number}: unsupported complement kind {:?}",
                    columns[1]
                ));
            };
            let preposition = match (complement_kind, columns[2].trim()) {
                (NounGovernmentComplementKind::DirectObject, "") => None,
                (NounGovernmentComplementKind::DirectObject, _) => {
                    return Err(format!(
                        "noun government seed line {line_number}: direct_object must not specify a preposition"
                    ));
                }
                (NounGovernmentComplementKind::PrepositionalObject, "") => {
                    return Err(format!(
                        "noun government seed line {line_number}: prepositional_object requires a preposition"
                    ));
                }
                (NounGovernmentComplementKind::PrepositionalObject, value) => {
                    Some(morph_lookup_key(value))
                }
            };
            let mut allowed_cases = BTreeSet::new();
            for value in columns[3].split('|').map(str::trim).filter(|v| !v.is_empty()) {
                let Some(case) = Case::parse(value) else {
                    return Err(format!(
                        "noun government seed line {line_number}: unknown case {value:?}"
                    ));
                };
                allowed_cases.insert(case);
            }
            if lemma.is_empty() || allowed_cases.is_empty() || columns[4].trim().is_empty() {
                return Err(format!(
                    "noun government seed line {line_number}: lemma, cases, and source_id must be non-empty"
                ));
            }
            let key = (lemma.clone(), complement_kind, preposition.clone());
            if !seen.insert(key) {
                return Err(format!(
                    "noun government seed line {line_number}: duplicate frame for {lemma}"
                ));
            }
            registry
                .entries_by_lemma
                .entry(lemma.clone())
                .or_default()
                .push(NounGovernment {
                    lemma,
                    complement_kind,
                    preposition,
                    allowed_cases,
                    source_id: Some(SourceId::new(columns[4].trim())),
                    note: (!columns[5].trim().is_empty()).then(|| columns[5].trim().to_owned()),
                });
        }
        Ok(registry)
    }

    pub fn lookup(&self, lemma: &str) -> &[NounGovernment] {
        self.entries_by_lemma
            .get(&morph_lookup_key(lemma))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}
