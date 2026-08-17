#[allow(clippy::too_many_arguments)]
fn check_cmd(
    input: Option<PathBuf>,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    format: Format,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    timings: bool,
    fail_on: Option<SeverityArg>,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let text = read_input(input)?;
    let mut options = check_options(selection, suppressions)?;
    options.collect_timings = timings;
    options.execution_strategy = execution_strategy;
    let corpus = load_rules_corpus(&rules)?;
    validate_check_options(&corpus, &options)?;
    let forms = morph_forms_for_text(&text);
    let checker = checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        !no_curated_morph_supplement,
        Some(&forms),
    )?;
    let result = checker.check_with_options(&text, &options)?;

    let fail_threshold = fail_on.map(Severity::from);
    let threshold_reached = fail_threshold.is_some_and(|threshold| {
        result.issues().iter().any(|issue| issue.severity >= threshold)
    });

    match format {
        Format::Json => outln!("{}", serde_json::to_string_pretty(result.issues())?),
        Format::Human => print_human_issues(result.issues()),
    }

    if let Some(timings) = result.timings {
        eprintln!("Rule timings (microseconds, deterministic rule-id order):");
        for timing in timings.rules {
            eprintln!(
                "  {}\t{}\t{} issues",
                timing.rule_id, timing.elapsed_micros, timing.issue_count
            );
        }
    }

    if threshold_reached {
        flush_cli_stdout();
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }

    Ok(())
}

fn check_lines_cmd(
    input: Option<PathBuf>,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let text = read_input(input)?;
    let mut options = check_options(selection, suppressions)?;
    options.execution_strategy = execution_strategy;
    let corpus = load_rules_corpus(&rules)?;
    validate_check_options(&corpus, &options)?;
    let forms = morph_forms_for_text(&text);
    let checker = checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        !no_curated_morph_supplement,
        Some(&forms),
    )?;

    let mut output = cli_stdout_buffered();
    for line in text.split_terminator('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let result = checker.check_with_options(line, &options)?;
        serde_json::to_writer(&mut output, result.issues())?;
        output.write_all(b"\n")?;
    }
    flush_cli_output(&mut output);
    Ok(())
}
