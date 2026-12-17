fn checker_from_corpus_and_morph(
    corpus: Corpus,
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
) -> Result<Checker> {
    checker_with_morph_limit(
        corpus,
        morph_lexicon,
        include_curated_supplement,
        DEFAULT_CHECK_JSONL_MAX_CACHED_MORPH_FORMS,
    )
    .map(|(checker, _)| checker)
}

// All document, tree, fix/recheck and streaming paths must resolve the same
// vocabulary. Only an explicitly selected text dictionary uses the in-memory
// analyzer. A missing or broken installation must never enable demo rules.
fn checker_with_morph_limit(
    corpus: Corpus,
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    max_cached_forms: usize,
) -> Result<(Checker, bool)> {
    let explicit = morph_lexicon.is_some();
    let path = morph_lexicon.unwrap_or_else(default_morph_cache_path);
    if explicit && !looks_like_binary_morph_cache(&path) {
        let morph = load_tsv_morph_lexicon(&path, include_curated_supplement)?;
        return Ok((Checker::with_morph_lexicon(corpus, morph), false));
    }
    let opened = orthos::morph::IndexedMorphAnalyzer::open(
        &path,
        include_curated_supplement,
        max_cached_forms,
    )
    .with_context(|| format!(
        "indexed morphology requires current RLI3/RLL1 indexes for {}; run `orthos morph-install` or rebuild the cache with `orthos compile-lexicon --with-indexes`",
        path.display()
    ));
    let morph = if explicit {
        opened?
    } else {
        opened.with_context(|| format!(
            "failed to initialize default production morph cache {}", path.display()
        ))?
    };
    Ok((Checker::with_morph_analyzer(corpus, morph), true))
}

fn load_tsv_morph_lexicon(
    path: &std::path::Path,
    include_curated_supplement: bool,
) -> Result<MorphLexicon> {
    let loaded = MorphLexicon::load_tsv(path)
        .with_context(|| format!("failed to load morph lexicon {}", path.display()))?;
    Ok(if include_curated_supplement {
        loaded.with_curated_project_supplement()
    } else {
        loaded
    })
}

fn read_input(input: Option<PathBuf>) -> Result<String> {
    match input {
        Some(path) => fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display())),
        None => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf).context("failed to read STDIN")?;
            Ok(buf)
        }
    }
}

// Compare bytes, not timestamps or length alone: an editor can save a
// different document of the same size. Keep memory bounded on large inputs.
fn ensure_source_unchanged(path: &std::path::Path, source: &str) -> Result<()> {
    let matches = (|| -> io::Result<bool> {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.is_file() || metadata.len() != source.len() as u64 {
            return Ok(false);
        }
        let mut file = fs::File::open(path)?;
        let mut buffer = [0u8; 16 * 1024];
        for chunk in source.as_bytes().chunks(buffer.len()) {
            let actual = &mut buffer[..chunk.len()];
            file.read_exact(actual)?;
            if actual != chunk {
                return Ok(false);
            }
        }
        Ok(file.read(&mut buffer[..1])? == 0)
    })()
    .with_context(|| format!("cannot recheck {} before replacement", path.display()))?;
    anyhow::ensure!(
        matches,
        "refusing to overwrite {}: input changed since it was checked; rerun the command",
        path.display()
    );
    Ok(())
}

fn print_plan_summary(summary: &ExecutionPlanSummary) {
    outln!("Selected rules: {}", summary.selected_rule_count);
    outln!("Skipped rules: {}", summary.skipped_rule_count);

    if !summary.selected_rules.is_empty() {
        outln!("Selected:");
        for rule in &summary.selected_rules {
            outln!(
                "  {}\t{}\t{}\t{}\t{}\t{}",
                rule.rule_id,
                rule.domain,
                rule.severity,
                rule.status,
                rule.detector_kind,
                join_capabilities(&rule.required_capabilities)
            );
        }
    }

    if !summary.skipped_rules.is_empty() {
        outln!("Skipped:");
        for skipped in &summary.skipped_rules {
            outln!(
                "  {}\t{}",
                skipped.rule_id,
                format_skipped_reason(&skipped.reason)
            );
        }
    }
}

fn print_human_issues(issues: &[orthos::Issue]) {
    if issues.is_empty() {
        outln!("No issues found.");
        return;
    }

    for issue in issues {
        outln!(
            "{}:{}:{} [{}] {}: {}",
            issue.start.line,
            issue.start.column,
            issue.end.column,
            issue.rule_id,
            issue.severity,
            issue.message
        );
        if let Some(replacement) = &issue.replacement {
            outln!("  replacement: {replacement}");
        }
        if !issue.alternatives.is_empty() {
            outln!("  alternatives: {}", issue.alternatives.join(" / "));
        }
        if let Some(suggestion) = &issue.suggestion {
            outln!("  suggestion: {suggestion}");
        }
        if let Some(explanation) = &issue.explanation {
            outln!("  explanation: {explanation}");
        }
        if !issue.source_refs.is_empty() {
            outln!("  source_refs: {}", issue.source_refs.join(", "));
        }
        outln!("  excerpt: {}", issue.excerpt);
    }
}
