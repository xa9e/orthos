#[derive(Debug, Clone, Default)]
struct LemmaAnalysisIndex {
    entry_keys: Vec<String>,
    key_indices: HashMap<String, usize>,
    by_lemma: HashMap<String, Vec<(usize, usize)>>,
}

impl LemmaAnalysisIndex {
    fn build(entries: &HashMap<String, Vec<MorphAnalysis>>) -> Self {
        let mut index = Self {
            entry_keys: Vec::with_capacity(entries.len()),
            key_indices: HashMap::with_capacity(entries.len()),
            by_lemma: HashMap::new(),
        };
        for (key, analyses) in entries {
            index.replace_bucket(key, &[], analyses);
        }
        index
    }

    fn replace_bucket(&mut self, key: &str, old_lemmas: &[String], analyses: &[MorphAnalysis]) {
        let key_index = *self.key_indices.entry(key.to_owned()).or_insert_with(|| {
            let index = self.entry_keys.len();
            self.entry_keys.push(key.to_owned());
            index
        });
        for lemma in old_lemmas {
            if let Some(locators) = self.by_lemma.get_mut(lemma) {
                locators.retain(|&(index, _)| index != key_index);
                if locators.is_empty() {
                    self.by_lemma.remove(lemma);
                }
            }
        }
        for (analysis_index, analysis) in analyses.iter().enumerate() {
            self.by_lemma.entry(analysis.lemma.clone()).or_default().push((key_index, analysis_index));
        }
    }
}

#[derive(Debug, Default, Clone)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct MorphLexicon {
    entries: HashMap<String, Vec<MorphAnalysis>>,
    metadata: Vec<DictionaryMetadata>,
    capabilities: AnalyzerCapabilities,
    #[serde(skip)]
    lemma_index: std::sync::OnceLock<LemmaAnalysisIndex>,
}

impl MorphLexicon {
    fn from_parts(
        entries: HashMap<String, Vec<MorphAnalysis>>,
        metadata: Vec<DictionaryMetadata>,
        capabilities: AnalyzerCapabilities,
    ) -> Self {
        Self {
            entries,
            metadata,
            capabilities,
            lemma_index: std::sync::OnceLock::new(),
        }
    }

    pub fn empty() -> Self {
        Self::default()
    }

    pub fn demo() -> Self {
        let metadata = DictionaryMetadata::curated_project("project.demo_morph", "Built-in demo morphology TSV");
        Self::parse_tsv_with_metadata(include_str!("../../../data/lexicon/demo_morph.tsv"), metadata)
            .unwrap_or_else(|_| Self::parse_tsv(include_str!("../../../data/lexicon/demo_morph.tsv")))
            .with_curated_project_supplement()
    }

    pub fn curated_project_supplement() -> Self {
        let metadata = DictionaryMetadata::curated_project(
            "project.curated_morph_supplement",
            "Built-in curated morphology supplement",
        );
        Self::parse_tsv_with_metadata(
            include_str!("../../../data/lexicon/curated_morph_supplement.tsv"),
            metadata,
        )
        .expect("built-in curated morphology supplement must be valid")
    }

    pub fn technical_project_supplement() -> Self {
        built_in_technical_project_supplement()
    }

    pub fn merge(&mut self, other: Self) {
        for (key, analyses) in other.entries {
            let bucket = self.entries.entry(key.clone()).or_default();
            let old_lemmas = if self.lemma_index.get().is_some() {
                let mut lemmas = bucket.iter().map(|analysis| analysis.lemma.clone()).collect::<Vec<_>>();
                lemmas.sort_unstable();
                lemmas.dedup();
                lemmas
            } else {
                Vec::new()
            };
            bucket.extend(analyses);
            normalize_merged_bucket(bucket);
            if let Some(index) = self.lemma_index.get_mut() {
                index.replace_bucket(&key, &old_lemmas, bucket);
            }
        }
        for metadata in other.metadata {
            if !self
                .metadata
                .iter()
                .any(|existing| existing.source_id == metadata.source_id)
            {
                self.metadata.push(metadata);
            }
        }
        self.metadata
            .sort_by(|left, right| left.source_id.cmp(&right.source_id));
        self.capabilities = AnalyzerCapabilities::project_lexicon(&self.metadata);
    }

    pub fn with_curated_project_supplement(mut self) -> Self {
        self.merge(Self::curated_project_supplement());
        self.merge(Self::technical_project_supplement());
        self
    }

    pub fn load_tsv(path: impl AsRef<Path>) -> Result<Self, io::Error> {
        let content = fs::read_to_string(path)?;
        Ok(Self::parse_tsv(&content))
    }

    pub fn parse_tsv(content: &str) -> Self {
        let metadata = DictionaryMetadata::curated_project("project.inline_tsv", "Inline project morphology TSV");
        parse_project_tsv(content, metadata, MalformedLinePolicy::Skip).unwrap_or_default()
    }

    pub fn parse_tsv_with_metadata(
        content: &str,
        metadata: DictionaryMetadata,
    ) -> Result<Self, DictionaryImportError> {
        parse_project_tsv(content, metadata, MalformedLinePolicy::Reject)
    }

    pub fn len(&self) -> usize {
        self.entries.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn metadata(&self) -> &[DictionaryMetadata] {
        &self.metadata
    }

    pub fn capabilities(&self) -> &AnalyzerCapabilities {
        &self.capabilities
    }

    pub fn analyze(&self, token: &str) -> Vec<MorphAnalysis> {
        <Self as MorphAnalyzer>::analyze(self, token)
    }

    pub fn attach_stress_records(&mut self, records: &[StressRecord]) -> usize {
        let mut attached = 0;
        for record in records {
            let Some(analyses) = self.entries.get_mut(&morph_lookup_key(&record.form)) else {
                continue;
            };
            for analysis in analyses {
                if record.matches_analysis(analysis) {
                    analysis.stress = record.stress.clone();
                    if analysis.source_id.is_none() {
                        analysis.source_id = record.source_id.clone();
                    }
                    attached += 1;
                }
            }
        }

        if attached > 0 {
            for metadata in &mut self.metadata {
                metadata.has_stress = true;
            }
            self.capabilities = AnalyzerCapabilities::project_lexicon(&self.metadata);
        }

        attached
    }
}


include!("in_memory/technical.rs");
include!("in_memory/technical_compounds.rs");
include!("in_memory/case_syncretism.rs");

fn analysis_has_secondary_case(analysis: &MorphAnalysis) -> bool {
    matches!(
        analysis.features.case,
        Some(Case::Locative | Case::Partitive | Case::Vocative)
    )
}

fn analyses_share_canonical_paradigm(left: &MorphAnalysis, right: &MorphAnalysis) -> bool {
    left.lemma_id.is_some()
        && left.lemma_id == right.lemma_id
        && left.paradigm_id.is_some()
        && left.paradigm_id == right.paradigm_id
        && left.source_id == right.source_id
}

fn normalize_merged_bucket(bucket: &mut Vec<MorphAnalysis>) {
    bucket.sort_by(|left, right| {
        left.form
            .cmp(&right.form)
            .then_with(|| left.lemma.cmp(&right.lemma))
            .then_with(|| left.pos.cmp(&right.pos))
            .then_with(|| left.features.raw_tags.cmp(&right.features.raw_tags))
            .then_with(|| left.lemma_id.cmp(&right.lemma_id))
            .then_with(|| left.paradigm_id.cmp(&right.paradigm_id))
            .then_with(|| left.source_id.cmp(&right.source_id))
    });
    bucket.dedup();
}

fn analyze_surface_bucket(token: &str, bucket: &[MorphAnalysis]) -> Vec<MorphAnalysis> {
    // Entries are bucketed under the ё-folded key, so a bucket can mix
    // analyses for spellings that differ only in ё (колеса/колёса).
    // An explicit ё in the token is trusted as a disambiguator; a token
    // without ё keeps the whole bucket as genuine ambiguity. OpenCorpora
    // occasionally spells only a secondary-case form without ё inside the
    // same canonical paradigm (счёту/datv, счету/loc2). Preserve only such
    // typed secondary cases instead of reopening the whole folded bucket.
    let lowered = lower_ru(token);
    if lowered.contains('ё') {
        let exact = bucket
            .iter()
            .filter(|analysis| lower_ru(&analysis.form) == lowered)
            .collect::<Vec<_>>();
        if !exact.is_empty() {
            return expand_russian_adjective_case_syncretism(
                bucket
                .iter()
                .filter(|analysis| {
                    lower_ru(&analysis.form) == lowered
                        || (analysis_has_secondary_case(analysis)
                            && exact.iter().any(|exact_analysis| {
                                analyses_share_canonical_paradigm(
                                    exact_analysis,
                                    analysis,
                                )
                            }))
                })
                .cloned()
                .collect(),
            );
        }
    }
    expand_russian_adjective_case_syncretism(bucket.to_vec())
}

impl MorphLexicon {
    fn raw_analyses_for_lemma(&self, lemma: &str) -> Vec<MorphAnalysis> {
        let index = self
            .lemma_index
            .get_or_init(|| LemmaAnalysisIndex::build(&self.entries));
        index
            .by_lemma
            .get(lemma)
            .into_iter()
            .flatten()
            .filter_map(|(entry_key_index, analysis_index)| {
                let entry_key = index.entry_keys.get(*entry_key_index)?;
                self.entries.get(entry_key)?.get(*analysis_index).cloned()
            })
            .collect()
    }
}

fn finish_lemma_analyses(mut out: Vec<MorphAnalysis>) -> Vec<MorphAnalysis> {
    out.sort_by(|left, right| {
        left.form
            .cmp(&right.form)
            .then_with(|| left.pos.cmp(&right.pos))
            .then_with(|| left.features.raw_tags.cmp(&right.features.raw_tags))
    });
    out.dedup_by(|left, right| {
        left.form == right.form
            && left.pos == right.pos
            && left.features.raw_tags == right.features.raw_tags
    });
    expand_russian_adjective_case_syncretism(out)
}

impl MorphAnalyzer for MorphLexicon {
    fn has_large_opencorpora(&self) -> bool {
        large_opencorpora_vocabulary(self.entries.len(), &self.metadata)
    }

    fn analyze(&self, token: &str) -> Vec<MorphAnalysis> {
        let Some(bucket) = self.entries.get(&morph_lookup_key(token)) else {
            return technical_compound_parts(token)
                .map(|(prefix, head)| {
                    project_technical_compound_analyses(prefix, self.analyze(head))
                })
                .unwrap_or_default();
        };
        analyze_surface_bucket(token, bucket)
    }

    fn analyses_for_lemma(&self, lemma: &str) -> Vec<MorphAnalysis> {
        if let Some((prefix, head_lemma)) = technical_compound_parts(lemma) {
            return project_technical_compound_analyses(
                prefix,
                self.analyses_for_lemma(head_lemma),
            );
        }
        finish_lemma_analyses(self.raw_analyses_for_lemma(lemma))
    }

    fn metadata(&self) -> Vec<DictionaryMetadata> {
        self.metadata.clone()
    }

    fn capabilities(&self) -> AnalyzerCapabilities {
        self.capabilities.clone()
    }
}
