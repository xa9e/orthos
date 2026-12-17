struct TreeFixPlan {
    path: PathBuf,
    source: String,
    fixed: orthos::PostconditionSafeFixClosure,
}

fn write_tree_fixes(plans: &[TreeFixPlan]) -> Result<()> {
    // An edit made during planning should abort the entire batch before
    // any writes. Each replacement also rechecks its own source later.
    let changed = plans.iter().filter(|plan| plan.fixed.text() != plan.source);
    for plan in changed.clone() {
        ensure_source_unchanged(&plan.path, &plan.source)?;
    }
    for plan in changed {
        write_text_atomic(&plan.path, plan.fixed.text(), Some(&plan.source))?;
    }
    Ok(())
}

struct FixTreeCommandArgs {
    tree: TreeInputArgs,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    morph_requirements: MorphRequirementArgs,
    in_place: bool,
    fail_on_changes: bool,
    format: TreeFormat,
    jobs: Option<usize>,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
    morphology_policy: ProjectMorphologyPolicy,
}

fn fix_tree_cmd(args: FixTreeCommandArgs) -> Result<()> {
    let FixTreeCommandArgs {
        tree,
        rules,
        morph_lexicon,
        no_curated_morph_supplement,
        morph_requirements,
        in_place,
        fail_on_changes,
        format,
        jobs,
        selection,
        suppressions,
        execution_strategy,
        morphology_policy,
    } = args;
    if tree.staged || tree.changed_from.is_some() {
        anyhow::bail!(
            "fix-tree does not rewrite Git snapshots selected by --staged/--changed-from; use check-tree for snapshot checks, or pass working-tree paths/--tracked to fix-tree and stage the result afterwards"
        );
    }
    let files = resolve_tree_files(&tree)?;
    if files.is_empty() {
        let corpus = load_rules_corpus(&rules)?;
        let mut options = check_options(selection, suppressions)?;
        options.execution_strategy = execution_strategy;
        validate_check_options(&corpus, &options)?;
        if !tree.quiet {
            eprintln!(
                "{} 0/0 files; 0 verified fixes.",
                if in_place { "Changed" } else { "Would change" }
            );
        }
        return Ok(());
    }
    morph_requirements.enforce(
        morph_lexicon.clone(),
        !no_curated_morph_supplement,
    )?;
    enforce_morphology_policy_for_source(
        morph_lexicon.clone(),
        !no_curated_morph_supplement,
        &morphology_policy,
    )?;
    if in_place {
        for path in &files {
            validate_atomic_write_target(path)?;
        }
    }

    // Read every file before checker construction or writes. A bad/invalid file
    // therefore aborts the command before any in-place mutation is possible.
    let mut documents = Vec::with_capacity(files.len());
    let mut requested_forms = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for path in files {
        // Do not plan two replacements for one file selected via aliases.
        let target = fs::canonicalize(&path)
            .with_context(|| format!("failed to resolve {}", path.display()))?;
        if !seen.insert(target) {
            continue;
        }
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        requested_forms.extend(morph_forms_for_text(&text));
        documents.push((path, text));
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

    // Plan and postcondition-check every document before the first write.
    let jobs = jobs.unwrap_or_else(default_tree_jobs);
    let document_workers = jobs.min(documents.len()).max(1);
    let cpu_budget = std::thread::available_parallelism().map_or(1, |count| count.get());
    let checker = checker.with_rule_worker_limit((cpu_budget / document_workers).max(1));
    let fixed = run_tree_document_jobs(&documents, jobs, &|path, text| {
        let checked = checker
            .check_with_options(text, &options)
            .with_context(|| format!("failed to check {}", path.display()))?;
        let planned = apply_verified_issue_replacements(text, checked.checked_issues());
        retain_postcondition_safe_fix_closure(text, &checked, planned, |candidate| {
            checker.check_with_options(candidate, &options)
        })
    })?;
    let plans = documents
        .into_iter()
        .zip(fixed)
        .map(|((path, source), fixed)| TreeFixPlan {
            path,
            source,
            fixed,
        })
        .collect::<Vec<_>>();

    let changed_files = plans
        .iter()
        .filter(|plan| plan.fixed.text() != plan.source)
        .count();
    let applied_fixes = plans
        .iter()
        .map(|plan| plan.fixed.applied_count())
        .sum::<usize>();

    if in_place {
        write_tree_fixes(&plans)?;
    }

    let artifact_uris = TreeArtifactUris::new(&tree);
    let mut output = cli_stdout_buffered();
    for plan in &plans {
        let changed = plan.fixed.text() != plan.source;
        match format {
            TreeFormat::Human => {
                if changed || !plan.fixed.skipped().is_empty() {
                    outln_to!(
                        output,
                        "{}: {} verified fixes across {} stages; {} skipped{}",
                        plan.path.display(),
                        plan.fixed.applied_count(),
                        plan.fixed.stage_count(),
                        plan.fixed.skipped().len(),
                        if in_place && changed { "; written" } else { "" }
                    );
                }
            }
            TreeFormat::Jsonl => {
                let row = serde_json::json!({
                    "path": plan.path.to_string_lossy(),
                    "path_uri": artifact_uris.uri(&plan.path),
                    "changed": changed,
                    "written": in_place && changed,
                    "source_sha256": sha256_text(&plan.source),
                    "result_sha256": sha256_text(plan.fixed.text()),
                    "applied_fixes": plan.fixed.applied_count(),
                    "stages": plan.fixed.stage_count(),
                    "stage_fixes": fix_stage_rows(&plan.fixed),
                    "skipped": plan.fixed.skipped(),
                });
                serde_json::to_writer(&mut output, &row)?;
                output.write_all(b"\n")?;
            }
        }
    }
    flush_cli_output(&mut output);
    if !tree.quiet {
        eprintln!(
            "{} {}/{} files; {} verified fixes.",
            if in_place { "Changed" } else { "Would change" },
            changed_files,
            plans.len(),
            applied_fixes
        );
    }

    if fail_on_changes && changed_files > 0 {
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }
    Ok(())
}
