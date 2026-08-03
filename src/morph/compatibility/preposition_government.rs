#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrepositionGovernment {
    pub preposition: String,
    pub allowed_cases: BTreeSet<Case>,
    pub source_id: Option<SourceId>,
    pub note: Option<String>,
}

impl PrepositionGovernment {
    pub fn new(preposition: impl Into<String>, allowed_cases: impl IntoIterator<Item = Case>) -> Self {
        Self {
            preposition: lower_ru(&preposition.into()),
            allowed_cases: allowed_cases.into_iter().collect(),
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

#[derive(Debug, Clone, Default)]
pub struct PrepositionGovernmentRegistry {
    entries: HashMap<String, Vec<PrepositionGovernment>>,
    fixed_complements: BTreeSet<(String, String)>,
}

pub fn is_known_russian_preposition(surface: &str) -> bool {
    static PREPOSITIONS: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    PREPOSITIONS
        .get_or_init(|| PrepositionGovernmentRegistry::russian_seed().prepositions())
        .contains(&lower_ru(surface))
}

impl PrepositionGovernmentRegistry {
    pub fn insert(&mut self, government: PrepositionGovernment) {
        self.entries
            .entry(government.preposition.clone())
            .or_default()
            .push(government);
    }

    pub fn russian_seed() -> Self {
        let mut registry = Self::default();
        registry.insert_many("без", [Case::Genitive], "negative/source genitive");
        registry.insert_many("для", [Case::Genitive], "purpose genitive");
        registry.insert_many("до", [Case::Genitive], "limit genitive");
        registry.insert_many("из", [Case::Genitive], "source genitive");
        registry.insert_many("от", [Case::Genitive], "source genitive");
        registry.insert_many("у", [Case::Genitive], "possessive/location genitive");
        registry.insert_many("около", [Case::Genitive], "near genitive");
        registry.insert_many("вокруг", [Case::Genitive], "around genitive");
        registry.insert_many("после", [Case::Genitive], "posterior genitive");
        registry.insert_many("против", [Case::Genitive], "opposition genitive");
        registry.insert_many("к", [Case::Dative], "direction dative");
        registry.insert_many("согласно", [Case::Dative], "normative dative");
        registry.insert_many("благодаря", [Case::Dative], "causal dative");
        registry.insert_many("вопреки", [Case::Dative], "concessive dative");
        registry.insert_many(
            "о",
            [Case::Prepositional, Case::Accusative],
            "topic prepositional; collision accusative (о стену)",
        );
        registry.insert_many(
            "об",
            [Case::Prepositional, Case::Accusative],
            "topic prepositional; collision accusative (об стену)",
        );
        registry.insert_many("при", [Case::Prepositional], "circumstantial prepositional");
        registry.insert_many("между", [Case::Instrumental], "between instrumental");
        registry.insert_many("над", [Case::Instrumental], "above instrumental");
        registry.insert_many(
            "под",
            [Case::Instrumental, Case::Accusative],
            "location instrumental; direction accusative (под стол)",
        );
        registry.insert_many(
            "в",
            [Case::Prepositional, Case::Accusative],
            "location prepositional; direction accusative",
        );
        registry.insert_many(
            "во",
            [Case::Prepositional, Case::Accusative],
            "location prepositional; direction accusative",
        );
        registry.insert_many(
            "на",
            [Case::Prepositional, Case::Accusative],
            "location prepositional; direction accusative",
        );
        registry.insert_many(
            "с",
            [Case::Genitive, Case::Accusative, Case::Instrumental],
            "source genitive; comitative instrumental; measure accusative",
        );
        registry.insert_many(
            "со",
            [Case::Genitive, Case::Accusative, Case::Instrumental],
            "source genitive; comitative instrumental; measure accusative",
        );
        registry.insert_many(
            "по",
            [Case::Dative, Case::Accusative, Case::Prepositional],
            "distributive dative; limit accusative; temporal prepositional (по прибытии)",
        );
        registry.insert_many(
            "за",
            [Case::Accusative, Case::Instrumental],
            "direction accusative; location instrumental",
        );
        registry.insert_many("перед", [Case::Instrumental], "anterior instrumental");
        registry.insert_many("через", [Case::Accusative], "path accusative");
        registry.insert_many("про", [Case::Accusative], "topic accusative");
        registry.insert_many("ради", [Case::Genitive], "purpose genitive");
        registry.insert_many("кроме", [Case::Genitive], "exception genitive");
        registry.insert_many("среди", [Case::Genitive], "among genitive");
        registry.insert_many("возле", [Case::Genitive], "near genitive");
        registry.insert_many("из-за", [Case::Genitive], "causal/source genitive");
        registry.insert_many("из-под", [Case::Genitive], "source genitive");
        registry.fixed_complements = parse_fixed_preposition_complements(include_str!(
            "../../../data/grammar/preposition_fixed_complements.seed.tsv"
        ))
        .expect("built-in fixed preposition complement seed must be valid");
        registry
    }

    fn insert_many(
        &mut self,
        preposition: &str,
        cases: impl IntoIterator<Item = Case>,
        note: &str,
    ) {
        let mut government = PrepositionGovernment::new(preposition, cases);
        government.source_id = Some(SourceId::new("project.preposition_government_seed"));
        government.note = Some(note.to_string());
        self.insert(government);
    }

    pub fn allows_fixed_surface(&self, preposition: &str, complement: &str) -> bool {
        self.fixed_complements
            .contains(&(lower_ru(preposition), lower_ru(complement)))
    }

    pub fn allows_fixed_complement(
        &self,
        preposition: &str,
        analyses: &[MorphAnalysis],
    ) -> bool {
        analyses
            .iter()
            .any(|analysis| self.allows_fixed_surface(preposition, &analysis.form))
    }

    pub fn prepositions(&self) -> BTreeSet<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn lookup(&self, preposition: &str) -> &[PrepositionGovernment] {
        self.entries
            .get(&lower_ru(preposition))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn allows_case(&self, preposition: &str, case: Case) -> MorphCompatibility {
        let entries = self.lookup(preposition);
        if entries.is_empty() {
            return MorphCompatibility::Unknown;
        }
        if entries.iter().any(|entry| entry.allows_case(case)) {
            MorphCompatibility::Compatible
        } else {
            MorphCompatibility::Incompatible
        }
    }
}

/// Backward-compatible function name from the first demo implementation.
pub fn compatible_adj_noun(adj: &MorphAnalysis, noun: &MorphAnalysis) -> bool {
    can_agree_as_adj_noun(adj, noun)
}

fn has_normalized_tag(features: &MorphFeatures, tag: &str) -> bool {
    features.normalized_tags.contains(&normalize_tag(tag))
}

fn agreement_compatibility(
    left: AgreementSignature,
    right: AgreementSignature,
) -> MorphCompatibility {
    let case = case_compatibility(left.case, right.case);
    let number = number_compatibility(left.number, right.number);
    let gender = gender_compatibility(left.number, right.number, left.gender, right.gender);

    if matches!(case, MorphCompatibility::Incompatible)
        || matches!(number, MorphCompatibility::Incompatible)
        || matches!(gender, MorphCompatibility::Incompatible)
    {
        MorphCompatibility::Incompatible
    } else if matches!(case, MorphCompatibility::Unknown)
        || matches!(number, MorphCompatibility::Unknown)
        || matches!(gender, MorphCompatibility::Unknown)
    {
        MorphCompatibility::Unknown
    } else {
        MorphCompatibility::Compatible
    }
}

fn governed_case_number_compatibility(
    numeral_case: Option<Case>,
    noun_case: Option<Case>,
    noun_number: Option<Number>,
    expected_case: Case,
    expected_number: Number,
) -> MorphCompatibility {
    match numeral_case {
        Some(Case::Nominative | Case::Accusative) => {}
        Some(_) => return MorphCompatibility::Unknown,
        None => return MorphCompatibility::Unknown,
    }

    match (noun_case, noun_number) {
        (Some(case), Some(number)) if case == expected_case && number == expected_number => {
            MorphCompatibility::Compatible
        }
        (Some(_), Some(_)) => MorphCompatibility::Incompatible,
        _ => MorphCompatibility::Unknown,
    }
}

fn unique_signatures(analyses: &[&MorphAnalysis]) -> BTreeSet<AgreementSignature> {
    analyses
        .iter()
        .map(|analysis| analysis.agreement_signature())
        .collect()
}

fn optional_value_compatibility<T: Eq>(left: Option<T>, right: Option<T>) -> MorphCompatibility {
    match (left, right) {
        (Some(left), Some(right)) if left == right => MorphCompatibility::Compatible,
        (Some(_), Some(_)) => MorphCompatibility::Incompatible,
        _ => MorphCompatibility::Unknown,
    }
}

#[allow(dead_code)]
fn gender_compatible(
    left_number: Option<Number>,
    right_number: Option<Number>,
    left_gender: Option<Gender>,
    right_gender: Option<Gender>,
) -> bool {
    gender_compatibility(left_number, right_number, left_gender, right_gender).permits_conservative_match()
}

fn normalize_tag(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('@')
        .to_lowercase()
        .replace('-', "_")
}
fn parse_fixed_preposition_complements(
    content: &str,
) -> Result<BTreeSet<(String, String)>, String> {
    let mut entries = BTreeSet::new();
    for (line_index, raw_line) in content.lines().enumerate() {
        let line_number = line_index + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let columns = line.split('\t').collect::<Vec<_>>();
        if columns.len() != 3 {
            return Err(format!(
                "line {line_number}: expected preposition, surface and class"
            ));
        }
        let preposition = lower_ru(columns[0].trim());
        let surface = lower_ru(columns[1].trim());
        let class = columns[2].trim();
        if preposition.is_empty() || surface.is_empty() || class.is_empty() {
            return Err(format!("line {line_number}: empty field"));
        }
        if !entries.insert((preposition.clone(), surface.clone())) {
            return Err(format!(
                "line {line_number}: duplicate fixed complement {preposition} {surface}"
            ));
        }
    }
    if entries.is_empty() {
        return Err("fixed preposition complement seed is empty".to_owned());
    }
    Ok(entries)
}
