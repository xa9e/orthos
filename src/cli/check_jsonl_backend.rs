struct CheckJsonlBackend {
    checker: Checker,
    max_request_forms: Option<usize>,
}

impl CheckJsonlBackend {
    fn new(
        corpus: Corpus,
        morph_lexicon: Option<PathBuf>,
        include_curated_supplement: bool,
        max_cached_forms: usize,
    ) -> Result<Self> {
        let (checker, indexed) = checker_with_morph_limit(
            corpus,
            morph_lexicon,
            include_curated_supplement,
            max_cached_forms,
        )?;
        Ok(Self {
            checker,
            max_request_forms: indexed.then_some(max_cached_forms),
        })
    }

    fn check(&mut self, text: &str, options: &CheckOptions) -> Result<orthos::CheckResult> {
        if let Some(limit) = self.max_request_forms {
            // A document's input vocabulary and the resident lookup cache
            // have separate budgets. Never reject a one-word request because
            // its spelling rule explored another dictionary form.
            let requested = tokenize(text)
                .into_iter()
                .filter(|token| matches!(token.kind, TokenKind::Word | TokenKind::Number))
                .map(|token| lower_ru(token.text))
                .collect::<BTreeSet<_>>();
            if requested.len() > limit {
                anyhow::bail!(
                    "request needs {} unique morphology forms; --max-cached-morph-forms is {}",
                    requested.len(),
                    limit
                );
            }
        }
        self.checker.check_with_options(text, options)
    }
}
