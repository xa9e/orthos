fn checker_from_paths_for_text(
    rules: PathBuf,
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    text: &str,
) -> Result<Checker> {
    let corpus = Corpus::load_dir(&rules)?;
    let forms = morph_forms_for_text(text);
    checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        include_curated_supplement,
        Some(&forms),
    )
}

fn checker_from_corpus_and_morph(
    corpus: Corpus,
    morph_lexicon: Option<PathBuf>,
    include_curated_supplement: bool,
    requested_forms: Option<&BTreeSet<String>>,
) -> Result<Checker> {
    let Some(path) = morph_lexicon else {
        let default_cache = std::path::Path::new("data/lexicon/opencorpora.bincache");
        let morph = load_default_morph_lexicon(default_cache, requested_forms);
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
    }
    MorphLexicon::demo()
}

fn load_morph_lexicon(
    path: PathBuf,
    requested_forms: Option<&BTreeSet<String>>,
    include_curated_supplement: bool,
) -> Result<MorphLexicon> {
    let loaded = if path.extension().is_some_and(|ext| ext == "bincache") {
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

fn print_plan_summary(summary: &ExecutionPlanSummary) {
    println!("Selected rules: {}", summary.selected_rule_count);
    println!("Skipped rules: {}", summary.skipped_rule_count);

    if !summary.selected_rules.is_empty() {
        println!("Selected:");
        for rule in &summary.selected_rules {
            println!(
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
        println!("Skipped:");
        for skipped in &summary.skipped_rules {
            println!(
                "  {}\t{}",
                skipped.rule_id,
                format_skipped_reason(&skipped.reason)
            );
        }
    }
}

fn print_human_issues(issues: &[orthos::Issue]) {
    if issues.is_empty() {
        println!("No issues found.");
        return;
    }

    for issue in issues {
        println!(
            "{}:{}:{} [{}] {}: {}",
            issue.start.line,
            issue.start.column,
            issue.end.column,
            issue.rule_id,
            issue.severity,
            issue.message
        );
        if let Some(replacement) = &issue.replacement {
            println!("  replacement: {replacement}");
        }
        if let Some(suggestion) = &issue.suggestion {
            println!("  suggestion: {suggestion}");
        }
        if let Some(explanation) = &issue.explanation {
            println!("  explanation: {explanation}");
        }
        if !issue.source_refs.is_empty() {
            println!("  source_refs: {}", issue.source_refs.join(", "));
        }
        println!("  excerpt: {}", issue.excerpt);
    }
}
