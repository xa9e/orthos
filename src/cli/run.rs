struct CheckCommandArgs {
    input: Option<PathBuf>,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    morph_requirements: MorphRequirementArgs,
    format: Format,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    timings: bool,
    fail_on: Option<SeverityArg>,
    execution_strategy: ExecutionStrategy,
}

fn check_cmd(args: CheckCommandArgs) -> Result<()> {
    let include_curated_supplement = !args.no_curated_morph_supplement;
    args.morph_requirements
        .enforce(args.morph_lexicon.clone(), include_curated_supplement)?;
    let text = read_input(args.input)?;
    let mut options = check_options(args.selection, args.suppressions)?;
    options.collect_timings = args.timings;
    options.execution_strategy = args.execution_strategy;
    let corpus = load_rules_corpus(&args.rules)?;
    validate_check_options(&corpus, &options)?;
    let forms = morph_forms_for_text(&text);
    let checker = checker_from_corpus_and_morph(
        corpus,
        args.morph_lexicon,
        include_curated_supplement,
        Some(&forms),
    )?;
    let result = checker.check_with_options(&text, &options)?;

    let fail_threshold = args.fail_on.map(Severity::from);
    let threshold_reached = fail_threshold.is_some_and(|threshold| {
        result.issues().iter().any(|issue| issue.severity >= threshold)
    });

    match args.format {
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

fn run_check_lines_reader(
    mut reader: impl std::io::BufRead,
    backend: &mut CheckJsonlBackend,
    options: &CheckOptions,
    max_line_bytes: usize,
    fail_threshold: Option<Severity>,
) -> Result<()> {
    let mut threshold_reached = false;
    let mut output = cli_stdout_buffered();
    let mut line_number = 0usize;
    while let Some(line) = read_bounded_utf8_line(&mut reader, max_line_bytes)? {
        line_number += 1;
        let line = match line {
            BoundedUtf8Line::Text(line) => line,
            BoundedUtf8Line::TooLarge(actual) => {
                flush_cli_output(&mut output);
                anyhow::bail!(
                    "check-lines input line {line_number} is {actual} bytes; maximum is {max_line_bytes}"
                );
            }
            BoundedUtf8Line::InvalidUtf8(error) => {
                flush_cli_output(&mut output);
                anyhow::bail!("check-lines input line {line_number} is not valid UTF-8: {error}");
            }
        };
        let result = backend
            .check(&line, options)
            .with_context(|| format!("check-lines failed on input line {line_number}"))?;
        threshold_reached |= fail_threshold.is_some_and(|threshold| {
            result.issues().iter().any(|issue| issue.severity >= threshold)
        });
        serde_json::to_writer(&mut output, result.issues())?;
        output.write_all(b"\n")?;
        // Streaming consumers should see one complete response row as soon as
        // the corresponding input record has been checked.
        flush_cli_output(&mut output);
    }
    if threshold_reached {
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }
    Ok(())
}

struct CheckLinesCommandArgs {
    input: Option<PathBuf>,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    fail_on: Option<SeverityArg>,
    max_line_bytes: usize,
    max_cached_morph_forms: usize,
    morph_requirements: MorphRequirementArgs,
    execution_strategy: ExecutionStrategy,
}

fn check_lines_cmd(args: CheckLinesCommandArgs) -> Result<()> {
    let include_curated_supplement = !args.no_curated_morph_supplement;
    args.morph_requirements
        .enforce(args.morph_lexicon.clone(), include_curated_supplement)?;
    let mut options = check_options(args.selection, args.suppressions)?;
    options.execution_strategy = args.execution_strategy;
    let corpus = load_rules_corpus(&args.rules)?;
    validate_check_options(&corpus, &options)?;
    let mut backend = CheckJsonlBackend::new(
        corpus,
        args.morph_lexicon,
        include_curated_supplement,
        args.max_cached_morph_forms,
    )?;
    let fail_threshold = args.fail_on.map(Severity::from);

    if let Some(path) = args.input {
        let file = fs::File::open(&path)
            .with_context(|| format!("failed to read check-lines input {}", path.display()))?;
        return run_check_lines_reader(
            io::BufReader::new(file),
            &mut backend,
            &options,
            args.max_line_bytes,
            fail_threshold,
        );
    }
    let stdin = io::stdin();
    run_check_lines_reader(
        stdin.lock(),
        &mut backend,
        &options,
        args.max_line_bytes,
        fail_threshold,
    )
}
