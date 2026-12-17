//! Read-only, exact RLI3/RLL1 lookup. A detector may ask about a form that
//! never occurred in a document, including a proposed correction. Neither
//! preloading text nor warming a previous request defines the vocabulary.
use super::*;
use anyhow::{Context, ensure};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

mod directory;
use directory::{Directory, IndexKind};

/// A full dictionary backed by the on-disk cache and both native indexes.
///
/// File descriptors are retained for one coherent release. Only the small
/// bucket directories and optional project supplements are loaded at startup.
/// The bounded FIFO holds dictionary hits, never arbitrary unknown user text.
/// If any indexed read fails, `Checker` rejects that and subsequent checks
/// instead of reporting a false unknown word. Reopen after fixing the files.
///
/// ```no_run
/// use orthos::{Checker, Corpus, MorphAnalyzer, morph::IndexedMorphAnalyzer};
///
/// # fn main() -> anyhow::Result<()> {
/// // The installation must include the matching .idx and .lidx sidecars.
/// let model = IndexedMorphAnalyzer::open("opencorpora.bincache", true, 256)?;
/// anyhow::ensure!(model.has_large_opencorpora(), "full OpenCorpora required");
/// let checker = Checker::with_morph_analyzer(Corpus::load_embedded()?, model);
/// let issues = checker.check("демократтия")?;
/// # Ok(())
/// # }
/// ```
///
/// Direct callers bypassing [`crate::Checker`] must call
/// [`MorphAnalyzer::check_health`] before interpreting empty results.
#[derive(Debug)]
pub struct IndexedMorphAnalyzer {
    reader: Mutex<Reader>,
    supplement: MorphLexicon,
    failure: OnceLock<String>,
    large_opencorpora: bool,
}

impl IndexedMorphAnalyzer {
    /// Open an RLM2 dictionary and its matching RLI3 and RLL1 sidecars.
    /// A positive surface bucket costs one slot; lemma lookups are charged
    /// by the number of readings so whole paradigms cannot evade the limit.
    /// Set `max_cached_forms` to zero to disable retention of lookup results.
    pub fn open(
        path: impl AsRef<Path>,
        include_curated_supplement: bool,
        max_cached_forms: usize,
    ) -> anyhow::Result<Self> {
        let path = path.as_ref();
        let file =
            fs::File::open(path).with_context(|| format!("open morphology {}", path.display()))?;
        let stamp = cache_stamp_from_metadata(&file.metadata()?);
        let mut cache = io::BufReader::with_capacity(CACHE_RANDOM_IO_BUFFER_BYTES, file);
        let mut magic = [0u8; 4];
        cache
            .read_exact(&mut magic)
            .map_err(|e| cache_err(path, e))?;
        ensure!(
            &magic == CACHE_MAGIC,
            "expected an RLM2 morphology cache at {}",
            path.display()
        );
        let count = read_u32(&mut cache, path)?;
        let forms = Directory::open(cache_index_path(path), IndexKind::Form, stamp)?;
        let lemmas = Directory::open(cache_lemma_index_path(path), IndexKind::Lemma, stamp)?;
        ensure!(
            forms.records == count,
            "morphology form count mismatch in {}",
            path.display()
        );
        let metadata_offset = forms.metadata_offset;
        ensure!(
            metadata_offset >= 8 && metadata_offset <= stamp.len.saturating_sub(8),
            "invalid morphology metadata offset in {}",
            path.display()
        );
        cache
            .seek(SeekFrom::Start(metadata_offset))
            .map_err(|e| cache_err(path, e))?;
        let metadata = read_cache_metadata(&mut cache, path)?;
        let large_opencorpora = large_opencorpora_vocabulary(count as usize, &metadata);
        let capabilities = AnalyzerCapabilities::project_lexicon(&metadata);
        let mut supplement = MorphLexicon::from_parts(HashMap::new(), metadata, capabilities);
        if include_curated_supplement {
            supplement = supplement.with_curated_project_supplement();
        }
        Ok(Self {
            reader: Mutex::new(Reader {
                cache,
                path: path.to_owned(),
                forms,
                lemmas,
                hits: HashMap::new(),
                fifo: VecDeque::new(),
                used: 0,
                limit: max_cached_forms,
            }),
            supplement,
            failure: OnceLock::new(),
            large_opencorpora,
        })
    }

    fn get(&self, key: Query) -> Option<Arc<[MorphAnalysis]>> {
        let mut reader = self
            .reader
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.failure.get().is_some() {
            return None;
        }
        match reader.lookup(key, &self.supplement) {
            Ok(hit) => hit,
            Err(err) => {
                self.failure.get_or_init(|| format!("{err:#}"));
                None
            }
        }
    }
}

impl MorphAnalyzer for IndexedMorphAnalyzer {
    fn has_large_opencorpora(&self) -> bool {
        self.large_opencorpora && self.failure.get().is_none()
    }

    fn analyze(&self, token: &str) -> Vec<MorphAnalysis> {
        if let Some(bucket) = self.get(Query::Form(morph_lookup_key(token))) {
            return analyze_surface_bucket(token, &bucket);
        }
        technical_compound_parts(token)
            .map(|(prefix, head)| project_technical_compound_analyses(prefix, self.analyze(head)))
            .unwrap_or_default()
    }

    fn analyses_for_lemma(&self, lemma: &str) -> Vec<MorphAnalysis> {
        if let Some((prefix, head)) = technical_compound_parts(lemma) {
            return project_technical_compound_analyses(prefix, self.analyses_for_lemma(head));
        }
        self.get(Query::Lemma(lemma.to_owned()))
            .map(|bucket| finish_lemma_analyses(bucket.to_vec()))
            .unwrap_or_default()
    }

    fn metadata(&self) -> Vec<DictionaryMetadata> {
        self.supplement.metadata.clone()
    }

    fn capabilities(&self) -> AnalyzerCapabilities {
        self.supplement.capabilities.clone()
    }

    fn check_health(&self) -> anyhow::Result<()> {
        if let Some(err) = self.failure.get() {
            anyhow::bail!("indexed morphology lookup failed: {err}");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Query {
    Form(String),
    Lemma(String),
}

#[derive(Debug)]
struct Reader {
    path: PathBuf,
    cache: io::BufReader<fs::File>,
    forms: Directory,
    lemmas: Directory,
    hits: HashMap<Query, Arc<[MorphAnalysis]>>,
    fifo: VecDeque<(Query, usize)>,
    used: usize,
    limit: usize,
}

impl Reader {
    fn lookup(
        &mut self,
        key: Query,
        supplement: &MorphLexicon,
    ) -> anyhow::Result<Option<Arc<[MorphAnalysis]>>> {
        if let Some(hit) = self.hits.get(&key) {
            return Ok(Some(hit.clone()));
        }
        let mut readings = Vec::new();
        let offsets = match &key {
            Query::Form(form) => self.forms.offsets(form)?,
            Query::Lemma(lemma) => self.lemmas.offsets(&morph_lookup_key(lemma))?,
        };
        for offset in offsets {
            let path = &self.path;
            ensure!(
                offset >= 8 && offset < self.forms.metadata_offset,
                "invalid morphology record offset in {}",
                path.display()
            );
            self.cache
                .seek(SeekFrom::Start(offset))
                .map_err(|e| cache_err(path, e))?;
            let stored = morph_lookup_key(&read_str(&mut self.cache, path)?);
            let count = read_u32(&mut self.cache, path)? as usize;
            ensure!(
                count <= 65_536,
                "invalid morphology reading count in {}",
                path.display()
            );
            let bucket = read_analysis_records(&mut self.cache, count, path)?;
            match &key {
                Query::Form(form) => {
                    ensure!(
                        &stored == form,
                        "morphology form index mismatch in {}",
                        path.display()
                    );
                    readings.extend(bucket);
                }
                Query::Lemma(lemma) => {
                    // RLL1 is ё-folded. Preserve the in-memory analyzer's
                    // exact lemma semantics, including labels and case.
                    let folded = morph_lookup_key(lemma);
                    ensure!(
                        bucket.iter().any(|a| morph_lookup_key(&a.lemma) == folded),
                        "morphology lemma index mismatch in {}",
                        path.display()
                    );
                    readings.extend(bucket.into_iter().filter(|a| &a.lemma == lemma));
                }
            }
        }
        let cost = match &key {
            Query::Form(form) => {
                if let Some(extra) = supplement.entries.get(form) {
                    readings.extend_from_slice(extra);
                    normalize_merged_bucket(&mut readings);
                }
                1
            }
            Query::Lemma(lemma) => {
                let extra = supplement.raw_analyses_for_lemma(lemma);
                if !extra.is_empty() {
                    readings.extend(extra);
                    normalize_merged_bucket(&mut readings);
                }
                readings.len()
            }
        };
        if readings.is_empty() {
            return Ok(None);
        }
        let hit: Arc<[MorphAnalysis]> = readings.into();
        if cost <= self.limit {
            while self.used > self.limit - cost {
                let (old, weight) = self
                    .fifo
                    .pop_front()
                    .expect("used slots have a corresponding entry");
                self.hits.remove(&old);
                self.used -= weight;
            }
            self.fifo.push_back((key.clone(), cost));
            self.hits.insert(key, hit.clone());
            self.used += cost;
        }
        Ok(Some(hit))
    }
}

#[cfg(test)]
mod tests;
