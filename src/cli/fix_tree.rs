struct TreeFixPlan {
    path: PathBuf,
    source: String,
    fixed: orthos::PostconditionSafeFixClosure,
}

#[allow(clippy::too_many_arguments)]
fn fix_tree_cmd(
    tree: TreeInputArgs,
    rules: PathBuf,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    in_place: bool,
    fail_on_changes: bool,
    format: TreeFormat,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let files = resolve_tree_files(&tree)?;
    if in_place {
        for path in &files {
            validate_atomic_write_target(path)?;
        }
    }

    // Read every file before checker construction or writes. A bad/invalid file
    // therefore aborts the command before any in-place mutation is possible.
    let mut documents = Vec::with_capacity(files.len());
    let mut requested_forms = BTreeSet::new();
    for path in files {
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        requested_forms.extend(morph_forms_for_text(&text));
        documents.push((path, text));
    }

    let corpus = Corpus::load_dir(&rules)?;
    let checker = checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        !no_curated_morph_supplement,
        Some(&requested_forms),
    )?;
    let mut options = check_options(selection, suppressions)?;
    options.execution_strategy = execution_strategy;

    // Plan and postcondition-check every document before the first write.
    let mut plans = Vec::with_capacity(documents.len());
    for (path, text) in documents {
        let checked = checker
            .check_with_options(&text, &options)
            .with_context(|| format!("failed to check {}", path.display()))?;
        let planned = apply_verified_issue_replacements(&text, checked.checked_issues());
        let fixed = retain_postcondition_safe_fix_closure(
            &text,
            &checked,
            planned,
            |candidate| checker.check_with_options(candidate, &options),
        )?;
        plans.push(TreeFixPlan {
            path,
            source: text,
            fixed,
        });
    }

    let changed_files = plans
        .iter()
        .filter(|plan| plan.fixed.text() != plan.source)
        .count();
    let applied_fixes = plans
        .iter()
        .map(|plan| plan.fixed.applied_count())
        .sum::<usize>();

    if in_place {
        for plan in plans.iter().filter(|plan| plan.fixed.text() != plan.source) {
            write_text_atomic(&plan.path, plan.fixed.text(), Some(&plan.path))?;
        }
    }

    let stdout = io::stdout();
    let mut output = io::BufWriter::new(stdout.lock());
    for plan in &plans {
        let changed = plan.fixed.text() != plan.source;
        match format {
            TreeFormat::Human => {
                if changed || !plan.fixed.skipped().is_empty() {
                    writeln!(
                        output,
                        "{}: {} verified fixes across {} stages; {} skipped{}",
                        plan.path.display(),
                        plan.fixed.applied_count(),
                        plan.fixed.stage_count(),
                        plan.fixed.skipped().len(),
                        if in_place && changed { "; written" } else { "" }
                    )?;
                }
            }
            TreeFormat::Jsonl => {
                let row = serde_json::json!({
                    "path": plan.path.to_string_lossy(),
                    "changed": changed,
                    "written": in_place && changed,
                    "applied_fixes": plan.fixed.applied_count(),
                    "stages": plan.fixed.stage_count(),
                    "skipped": plan.fixed.skipped(),
                });
                serde_json::to_writer(&mut output, &row)?;
                output.write_all(b"\n")?;
            }
        }
    }
    output.flush().context("failed to flush STDOUT")?;
    eprintln!(
        "{} {}/{} files; {} verified fixes.",
        if in_place { "Changed" } else { "Would change" },
        changed_files,
        plans.len(),
        applied_fixes
    );

    if fail_on_changes && changed_files > 0 {
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }
    Ok(())
}
