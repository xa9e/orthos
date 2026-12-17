fn print_check_tree_summary(files: usize, errors: usize, warnings: usize, infos: usize) {
    let issues = errors + warnings + infos;
    eprintln!(
        "Checked {files} {}; {issues} {} ({errors} errors, {warnings} warnings, {infos} info).",
        if files == 1 { "file" } else { "files" },
        if issues == 1 { "issue" } else { "issues" },
    );
}

struct CheckTreeCommandArgs {
    tree: TreeInputArgs,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    morph_requirements: MorphRequirementArgs,
    format: CheckTreeFormat,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    fail_on: Option<SeverityArg>,
    jobs: Option<usize>,
    execution_strategy: ExecutionStrategy,
    morphology_policy: ProjectMorphologyPolicy,
}

fn check_tree_cmd(args: CheckTreeCommandArgs) -> Result<()> {
    let CheckTreeCommandArgs {
        tree,
        rules,
        morph_lexicon,
        no_curated_morph_supplement,
        morph_requirements,
        format,
        selection,
        suppressions,
        fail_on,
        jobs,
        execution_strategy,
        morphology_policy,
    } = args;
    let files = resolve_tree_files(&tree)?;
    let artifact_uris = TreeArtifactUris::new(&tree);
    let morphology_status = build_morph_status_report(
        morph_lexicon.clone(),
        !no_curated_morph_supplement,
    );
    if files.is_empty() {
        let corpus = load_rules_corpus(&rules)?;
        let mut options = check_options(selection, suppressions)?;
        options.execution_strategy = execution_strategy;
        validate_check_options(&corpus, &options)?;
        if matches!(format, CheckTreeFormat::Sarif) {
            let mut output = cli_stdout_buffered();
            serde_json::to_writer_pretty(
                &mut output,
                &sarif_report(
                    &corpus,
                    &[],
                    &[],
                    &options.rule_filter,
                    &morphology_status,
                    &artifact_uris,
                )?,
            )?;
            output.write_all(b"\n")?;
            flush_cli_output(&mut output);
        }
        if !tree.quiet {
            print_check_tree_summary(0, 0, 0, 0);
        }
        return Ok(());
    }
    enforce_morphology_policy_for_source(
        morph_lexicon.clone(),
        !no_curated_morph_supplement,
        &morphology_policy,
    )?;
    morph_requirements.enforce(
        morph_lexicon.clone(),
        !no_curated_morph_supplement,
    )?;
    let documents = read_tree_documents_for_selection(&tree, &files)?;
    let mut requested_forms = BTreeSet::new();
    for (_path, text) in &documents {
        requested_forms.extend(morph_forms_for_text(text));
    }

    let corpus = load_rules_corpus(&rules)?;
    let mut options = check_options(selection, suppressions)?;
    options.execution_strategy = execution_strategy;
    validate_check_options(&corpus, &options)?;
    let checker = checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        !no_curated_morph_supplement,
        Some(&requested_forms),
    )?;
    let fail_threshold = fail_on.map(Severity::from);

    let jobs = jobs.unwrap_or_else(default_tree_jobs);
    let document_workers = jobs.min(documents.len()).max(1);
    let cpu_budget = std::thread::available_parallelism().map_or(1, |count| count.get());
    let checker = checker.with_rule_worker_limit((cpu_budget / document_workers).max(1));
    let results = run_tree_document_jobs(&documents, jobs, &|path, text| {
        checker
            .check_with_options(text, &options)
            .with_context(|| format!("failed to check {}", path.display()))
    })?;
    let threshold_reached = fail_threshold.is_some_and(|threshold| {
        results.iter().any(|result| {
            result
                .issues()
                .iter()
                .any(|issue| issue.severity >= threshold)
        })
    });
    let mut errors = 0usize;
    let mut warnings = 0usize;
    let mut infos = 0usize;
    for issue in results.iter().flat_map(|result| result.issues()) {
        match issue.severity {
            Severity::Error => errors += 1,
            Severity::Warning => warnings += 1,
            Severity::Info => infos += 1,
        }
    }

    let mut output = cli_stdout_buffered();
    match format {
        CheckTreeFormat::Human => {
            for ((path, _text), result) in documents.iter().zip(&results) {
                if !result.issues().is_empty() {
                    outln_to!(output, "{}", path.display());
                    for issue in result.issues() {
                        outln_to!(
                            output,
                            "  {}:{} {}: {}{}",
                            issue.start.line,
                            issue.start.column,
                            issue.rule_id,
                            issue.message,
                            issue
                                .replacement
                                .as_deref()
                                .map(|value| format!(" -> {value}"))
                                .unwrap_or_default()
                        );
                    }
                }
            }
        }
        CheckTreeFormat::Jsonl => {
            for ((path, text), result) in documents.iter().zip(&results) {
                let row = serde_json::json!({
                    "path": path.to_string_lossy(),
                    "path_uri": artifact_uris.uri(path),
                    "content_sha256": sha256_text(text),
                    "issues": result.issues(),
                });
                serde_json::to_writer(&mut output, &row)?;
                output.write_all(b"\n")?;
            }
        }
        CheckTreeFormat::Sarif => {
            serde_json::to_writer_pretty(
                &mut output,
                &sarif_report(
                    checker.corpus(),
                    &documents,
                    &results,
                    &options.rule_filter,
                    &morphology_status,
                    &artifact_uris,
                )?,
            )?;
            output.write_all(b"\n")?;
        }
    }
    flush_cli_output(&mut output);
    if !tree.quiet {
        print_check_tree_summary(documents.len(), errors, warnings, infos);
    }
    if threshold_reached {
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }
    Ok(())
}
