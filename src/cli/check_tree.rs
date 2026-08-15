#[allow(clippy::too_many_arguments)]
fn check_tree_cmd(
    tree: TreeInputArgs,
    rules: PathBuf,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    format: TreeFormat,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    fail_on: Option<SeverityArg>,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let files = resolve_tree_files(&tree)?;
    let mut documents = Vec::with_capacity(files.len());
    let mut requested_forms = BTreeSet::new();
    for path in files {
        let text = fs::read_to_string(&path)
            .with_context(|| format!("failed to read UTF-8 file {}", path.display()))?;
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
    let fail_threshold = fail_on.map(Severity::from);
    let mut threshold_reached = false;

    let stdout = io::stdout();
    let mut output = io::BufWriter::new(stdout.lock());
    for (path, text) in documents {
        let result = checker
            .check_with_options(&text, &options)
            .with_context(|| format!("failed to check {}", path.display()))?;
        threshold_reached |= fail_threshold.is_some_and(|threshold| {
            result.issues().iter().any(|issue| issue.severity >= threshold)
        });
        match format {
            TreeFormat::Human => {
                if !result.issues().is_empty() {
                    writeln!(output, "{}", path.display())?;
                    for issue in result.issues() {
                        writeln!(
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
                        )?;
                    }
                }
            }
            TreeFormat::Jsonl => {
                let row = serde_json::json!({
                    "path": path.to_string_lossy(),
                    "issues": result.issues(),
                });
                serde_json::to_writer(&mut output, &row)?;
                output.write_all(b"\n")?;
            }
        }
    }
    output.flush().context("failed to flush STDOUT")?;
    if threshold_reached {
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }
    Ok(())
}
