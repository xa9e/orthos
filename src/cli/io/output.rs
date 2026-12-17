fn checker_from_corpus_and_morph(
    corpus: Corpus,
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    requested_forms: Option<&BTreeSet<String>>,
) -> Result<Checker> {
    let Some(path) = morph_lexicon else {
        let default_cache = default_morph_cache_path();
        let morph = load_default_morph_lexicon(&default_cache, requested_forms);
        return Ok(Checker::with_morph_lexicon(corpus, morph));
    };
    let morph = load_morph_lexicon(path, requested_forms, include_curated_supplement)?;
    Ok(Checker::with_morph_lexicon(corpus, morph))
}

fn load_default_morph_lexicon(
    cache_path: &std::path::Path,
    requested_forms: Option<&BTreeSet<String>>,
) -> MorphLexicon {
    if cache_path.exists() {
        match load_morph_lexicon(cache_path.to_path_buf(), requested_forms, true) {
            Ok(morph) => return morph,
            Err(err) => eprintln!(
                "warning: failed to load default morph cache {} ({err:#}); falling back to bundled demo lexicon",
                cache_path.display()
            ),
        }
    } else {
        let install_hint = if is_user_morph_cache_path(cache_path) {
            "Run `orthos morph-install`"
        } else {
            "Run scripts/setup/install_morph_cache.sh from the Orthos checkout"
        };
        eprintln!(
            "warning: production morphology cache not found at {}; using bundled demo morphology. {install_hint} or pass --morph-lexicon.",
            cache_path.display()
        );
    }
    MorphLexicon::demo()
}

fn load_morph_lexicon(
    path: PathBuf,
    requested_forms: Option<&BTreeSet<String>>,
    include_curated_supplement: bool,
) -> Result<MorphLexicon> {
    let loaded = if looks_like_binary_morph_cache(&path) {
        let loaded = if let Some(forms) = requested_forms {
            MorphLexicon::load_cache_for_forms(&path, forms)
        } else {
            MorphLexicon::load_cache(&path)
        };
        loaded.with_context(|| format!("failed to load morph cache {}", path.display()))?
    } else {
        MorphLexicon::load_tsv(&path)
            .with_context(|| format!("failed to load morph lexicon {}", path.display()))?
    };
    Ok(if include_curated_supplement {
        loaded.with_curated_project_supplement()
    } else {
        loaded
    })
}

fn morph_forms_for_text(text: &str) -> BTreeSet<String> {
    let mut forms = BTreeSet::new();
    for token in tokenize(text) {
        if !matches!(token.kind, TokenKind::Word | TokenKind::Number) {
            continue;
        }

        let normalized = lower_ru(token.text);
        if normalized.is_empty() {
            continue;
        }
        if let Some(base) = normalized.strip_prefix("не")
            && base.chars().count() >= 2
        {
            forms.insert(base.to_owned());
        }
        if let Some(head) = technical_compound_head_for_preload(token.text) {
            forms.insert(lower_ru(head));
        }
        // The misspelled form may have no dictionary entry, so lemma
        // expansion alone cannot load the candidate needed by the rule.
        // Keep this bounded to one additional spelling per reflexive word.
        if token.kind == TokenKind::Word && normalized.chars().all(char::is_alphabetic) {
            if let Some(stem) = normalized.strip_suffix("ться") {
                if !stem.is_empty() {
                    forms.insert(format!("{stem}тся"));
                }
            } else if let Some(stem) = normalized.strip_suffix("тся")
                && !stem.is_empty()
            {
                forms.insert(format!("{stem}ться"));
            }
        }
        forms.insert(normalized);
    }
    forms
}

fn technical_compound_head_for_preload(value: &str) -> Option<&str> {
    let (separator_start, separator) = value
        .char_indices()
        .rev()
        .find(|(_, ch)| matches!(ch, '-' | '‑' | '–'))?;
    let head_start = separator_start + separator.len_utf8();
    let prefix = &value[..separator_start];
    let head = &value[head_start..];
    let prefix_has_latin_or_digit = prefix
        .chars()
        .any(|ch| ch.is_ascii_alphabetic() || ch.is_ascii_digit());
    let prefix_has_cyrillic = prefix
        .chars()
        .any(|ch| matches!(ch, '\u{0400}'..='\u{052F}'));
    let head_has_cyrillic = head
        .chars()
        .any(|ch| matches!(ch, '\u{0400}'..='\u{052F}'));
    let head_has_latin = head.chars().any(|ch| ch.is_ascii_alphabetic());
    (!prefix.is_empty()
        && !head.is_empty()
        && prefix_has_latin_or_digit
        && !prefix_has_cyrillic
        && head_has_cyrillic
        && !head_has_latin)
        .then_some(head)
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
