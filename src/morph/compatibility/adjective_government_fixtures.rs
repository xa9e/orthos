#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AdjectiveGovernmentFixture {
    pub key: AdjectiveGovernmentKey,
    pub valid_text: String,
    pub invalid_text: String,
    pub invalid_excerpt: String,
}

#[derive(Debug, Clone, Default)]
pub struct AdjectiveGovernmentFixtureSet {
    fixtures: Vec<AdjectiveGovernmentFixture>,
}

impl AdjectiveGovernmentFixtureSet {
    pub fn parse_tsv(tsv: &str) -> Result<Self, AdjectiveGovernmentSeedError> {
        let mut fixtures = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for (line_idx, raw_line) in tsv.lines().enumerate() {
            let line_number = line_idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let columns = raw_line.split('\t').map(str::trim).collect::<Vec<_>>();
            if columns.len() != 6 {
                return Err(AdjectiveGovernmentSeedError::new(
                    line_number,
                    "expected 6 tab-separated columns: lemma, complement_kind, preposition, valid_text, invalid_text, invalid_excerpt",
                ));
            }
            let lemma = morph_lookup_key(columns[0]);
            if lemma.is_empty() {
                return Err(AdjectiveGovernmentSeedError::new(
                    line_number,
                    "fixture lemma must be non-empty",
                ));
            }
            let (complement_kind, preposition) = match columns[1] {
                "direct_object" if columns[2].is_empty() => {
                    (AdjectiveGovernmentComplementKind::DirectObject, None)
                }
                "prepositional_object" if !columns[2].is_empty() => (
                    AdjectiveGovernmentComplementKind::PrepositionalObject,
                    Some(morph_lookup_key(columns[2])),
                ),
                "direct_object" => {
                    return Err(AdjectiveGovernmentSeedError::new(
                        line_number,
                        "direct_object fixture must not specify a preposition",
                    ));
                }
                "prepositional_object" => {
                    return Err(AdjectiveGovernmentSeedError::new(
                        line_number,
                        "prepositional_object fixture requires a preposition",
                    ));
                }
                other => {
                    return Err(AdjectiveGovernmentSeedError::new(
                        line_number,
                        format!("unsupported fixture complement kind `{other}`"),
                    ));
                }
            };
            for (field, value) in [
                ("valid_text", columns[3]),
                ("invalid_text", columns[4]),
                ("invalid_excerpt", columns[5]),
            ] {
                if value.is_empty() {
                    return Err(AdjectiveGovernmentSeedError::new(
                        line_number,
                        format!("fixture {field} must be non-empty"),
                    ));
                }
            }
            let key = AdjectiveGovernmentKey::new(
                lemma,
                complement_kind,
                preposition.as_deref(),
            )
            .ok_or_else(|| {
                AdjectiveGovernmentSeedError::new(line_number, "invalid fixture frame key")
            })?;
            if !seen.insert(key.clone()) {
                return Err(AdjectiveGovernmentSeedError::new(
                    line_number,
                    format!("duplicate adjective-government fixture `{}`", key.display_key()),
                ));
            }
            fixtures.push(AdjectiveGovernmentFixture {
                key,
                valid_text: columns[3].to_owned(),
                invalid_text: columns[4].to_owned(),
                invalid_excerpt: columns[5].to_owned(),
            });
        }
        Ok(Self { fixtures })
    }

    pub fn russian_seed() -> Self {
        Self::parse_tsv(include_str!("../../../data/grammar/adjective_government.fixtures.tsv"))
            .expect("built-in adjective-government fixtures must be valid")
    }

    pub fn fixtures(&self) -> &[AdjectiveGovernmentFixture] {
        &self.fixtures
    }

    pub fn missing_registry_entries(
        &self,
        registry: &AdjectiveGovernmentRegistry,
    ) -> Vec<AdjectiveGovernmentKey> {
        let fixture_keys = self
            .fixtures
            .iter()
            .map(|fixture| fixture.key.clone())
            .collect::<std::collections::BTreeSet<_>>();
        registry
            .entries()
            .into_iter()
            .map(AdjectiveGovernment::key)
            .filter(|key| !fixture_keys.contains(key))
            .collect()
    }

    pub fn unknown_fixture_entries(
        &self,
        registry: &AdjectiveGovernmentRegistry,
    ) -> Vec<AdjectiveGovernmentKey> {
        let registry_keys = registry
            .entries()
            .into_iter()
            .map(AdjectiveGovernment::key)
            .collect::<std::collections::BTreeSet<_>>();
        self.fixtures
            .iter()
            .map(|fixture| fixture.key.clone())
            .filter(|key| !registry_keys.contains(key))
            .collect()
    }
}
