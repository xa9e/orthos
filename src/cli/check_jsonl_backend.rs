#[derive(Debug, Clone)]
struct SharedMorphLexicon {
    inner: std::sync::Arc<std::sync::RwLock<MorphLexicon>>,
}

impl SharedMorphLexicon {
    fn new(lexicon: MorphLexicon) -> Self {
        Self {
            inner: std::sync::Arc::new(std::sync::RwLock::new(lexicon)),
        }
    }

    fn merge(&self, lexicon: MorphLexicon) {
        self.inner
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .merge(lexicon);
    }

    fn replace(&self, lexicon: MorphLexicon) {
        *self
            .inner
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = lexicon;
    }
}

impl orthos::MorphAnalyzer for SharedMorphLexicon {
    fn analyze(&self, token: &str) -> Vec<orthos::MorphAnalysis> {
        self.inner
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .analyze(token)
    }

    fn analyses_for_lemma(&self, lemma: &str) -> Vec<orthos::MorphAnalysis> {
        <MorphLexicon as orthos::MorphAnalyzer>::analyses_for_lemma(
            &self
                .inner
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            lemma,
        )
    }

    fn metadata(&self) -> Vec<orthos::DictionaryMetadata> {
        self.inner
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .metadata()
            .to_vec()
    }

    fn capabilities(&self) -> orthos::AnalyzerCapabilities {
        self.inner
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .capabilities()
            .clone()
    }
}

enum CheckJsonlBackend {
    Reusable(Checker),
    Indexed {
        checker: Checker,
        morph: SharedMorphLexicon,
        path: PathBuf,
        include_curated_supplement: bool,
        loaded_forms: BTreeSet<String>,
        max_cached_forms: usize,
    },
}

impl CheckJsonlBackend {
    fn indexed(
        corpus: Corpus,
        path: PathBuf,
        include_curated_supplement: bool,
        max_cached_forms: usize,
    ) -> Result<Self> {
        let status = build_morph_status_report(Some(path.clone()), include_curated_supplement);
        if !status.production_ready {
            anyhow::bail!(
                "check-jsonl binary morphology is not a valid production RLM2 cache: {}",
                path.display()
            );
        }
        if !status.indexes_ready {
            anyhow::bail!(
                "check-jsonl requires current RLI3/RLL1 indexes for {}; run `orthos morph-install` or rebuild the cache with `orthos compile-lexicon --with-indexes`",
                path.display()
            );
        }
        let empty = BTreeSet::new();
        let initial = load_morph_lexicon(
            path.clone(),
            Some(&empty),
            include_curated_supplement,
        )?;
        let morph = SharedMorphLexicon::new(initial);
        let checker = Checker::with_morph_analyzer(corpus, morph.clone());
        Ok(Self::Indexed {
            checker,
            morph,
            path,
            include_curated_supplement,
            loaded_forms: BTreeSet::new(),
            max_cached_forms,
        })
    }

    fn new(
        corpus: Corpus,
        morph_lexicon: Option<PathBuf>,
        include_curated_supplement: bool,
        max_cached_forms: usize,
    ) -> Result<Self> {
        if let Some(path) = morph_lexicon {
            if path.extension().is_some_and(|extension| extension == "bincache") {
                return Self::indexed(corpus, path, include_curated_supplement, max_cached_forms);
            }
            let checker = checker_from_corpus_and_morph(
                corpus,
                Some(path),
                include_curated_supplement,
                None,
            )?;
            return Ok(Self::Reusable(checker));
        }

        let path = default_morph_cache_path();
        if path.exists() {
            match Self::indexed(corpus.clone(), path.clone(), true, max_cached_forms) {
                Ok(backend) => return Ok(backend),
                Err(error) => eprintln!(
                    "warning: failed to initialize default morph cache {} ({error:#}); using bundled demo morphology",
                    path.display()
                ),
            }
        } else {
            eprintln!(
                "warning: production morphology cache not found at {}; using bundled demo morphology. Run `orthos morph-install` or pass --morph-lexicon.",
                path.display()
            );
        }
        Ok(Self::Reusable(Checker::with_morph_lexicon(
            corpus,
            MorphLexicon::demo(),
        )))
    }

    fn check(&mut self, text: &str, options: &CheckOptions) -> Result<orthos::CheckResult> {
        match self {
            Self::Reusable(checker) => checker.check_with_options(text, options),
            Self::Indexed {
                checker,
                morph,
                path,
                include_curated_supplement,
                loaded_forms,
                max_cached_forms,
            } => {
                let requested = morph_forms_for_text(text);
                if requested.len() > *max_cached_forms {
                    anyhow::bail!(
                        "request needs {} unique morphology forms; --max-cached-morph-forms is {}",
                        requested.len(),
                        max_cached_forms
                    );
                }
                let missing = requested
                    .difference(loaded_forms)
                    .cloned()
                    .collect::<BTreeSet<_>>();
                if loaded_forms.len().saturating_add(missing.len()) > *max_cached_forms {
                    let replacement = load_morph_lexicon(
                        path.clone(),
                        Some(&requested),
                        *include_curated_supplement,
                    )?;
                    morph.replace(replacement);
                    *loaded_forms = requested;
                } else if !missing.is_empty() {
                    let partial = MorphLexicon::load_cache_for_forms(&*path, &missing)
                        .with_context(|| format!("failed to load indexed morphology from {}", path.display()))?;
                    morph.merge(partial);
                    loaded_forms.extend(missing);
                }
                checker.check_with_options(text, options)
            }
        }
    }
}
