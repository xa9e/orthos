fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Check {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            timings,
            fail_on,
            execution_strategy,
        } => check_cmd(
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            timings,
            fail_on,
            execution_strategy.into(),
        ),
        Command::CheckTree {
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            fail_on,
            execution_strategy,
        } => check_tree_cmd(
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            selection,
            suppressions,
            fail_on,
            execution_strategy.into(),
        ),
        Command::CheckLines {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy,
        } => check_lines_cmd(
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy.into(),
        ),
        Command::FixTree {
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            in_place,
            fail_on_changes,
            format,
            selection,
            suppressions,
            execution_strategy,
        } => fix_tree_cmd(
            tree,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            in_place,
            fail_on_changes,
            format,
            selection,
            suppressions,
            execution_strategy.into(),
        ),
        Command::Fix {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            output,
            in_place,
            selection,
            suppressions,
            execution_strategy,
        } => fix_cmd(
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            output,
            in_place,
            selection,
            suppressions,
            execution_strategy.into(),
        ),
        Command::Debug {
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy,
        } => debug_cmd(
            input,
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            selection,
            suppressions,
            execution_strategy.into(),
        ),
        Command::Plan { rules, format, selection } => plan_cmd(rules, format, selection),
        Command::ListRules { rules, all, selection } => list_rules_cmd(rules, all, selection),
        Command::Validate { rules } => validate_cmd(rules),
        Command::TestExamples {
            rules,
            morph_lexicon,
            no_curated_morph_supplement,
            cross_rule_valid,
            selection,
        } => test_examples_cmd(
            rules,
            morph_lexicon,
            !no_curated_morph_supplement,
            cross_rule_valid,
            selection,
        ),
        Command::MorphStatus {
            morph_lexicon,
            no_curated_morph_supplement,
            format,
            require_production,
        } => morph_status_cmd(
            morph_lexicon,
            !no_curated_morph_supplement,
            format,
            require_production,
        ),
        Command::CompileLexicon {
            input,
            output,
            sorted_tsv,
        } => compile_lexicon_cmd(
            input,
            output,
            if sorted_tsv {
                LexiconCompileMode::StreamSortedTsv
            } else {
                LexiconCompileMode::LoadOrUpgrade
            },
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn check_cmd(
    input: Option<PathBuf>,
    rules: PathBuf,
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
    let checker = checker_from_paths_for_text(
        rules,
        morph_lexicon,
        !no_curated_morph_supplement,
        &text,
    )?;
    let mut options = check_options(selection, suppressions)?;
    options.collect_timings = timings;
    options.execution_strategy = execution_strategy;
    let result = checker.check_with_options(&text, &options)?;

    let fail_threshold = fail_on.map(Severity::from);
    let threshold_reached = fail_threshold.is_some_and(|threshold| {
        result.issues().iter().any(|issue| issue.severity >= threshold)
    });

    match format {
        Format::Json => println!("{}", serde_json::to_string_pretty(result.issues())?),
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
        io::stdout().flush().context("failed to flush STDOUT")?;
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }

    Ok(())
}

fn check_lines_cmd(
    input: Option<PathBuf>,
    rules: PathBuf,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let text = read_input(input)?;
    let checker = checker_from_paths_for_text(
        rules,
        morph_lexicon,
        !no_curated_morph_supplement,
        &text,
    )?;
    let mut options = check_options(selection, suppressions)?;
    options.execution_strategy = execution_strategy;

    let stdout = std::io::stdout();
    let mut output = std::io::BufWriter::new(stdout.lock());
    for line in text.split_terminator('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let result = checker.check_with_options(line, &options)?;
        serde_json::to_writer(&mut output, result.issues())?;
        std::io::Write::write_all(&mut output, b"\n")?;
    }
    std::io::Write::flush(&mut output)?;
    Ok(())
}

fn debug_cmd(
    input: Option<PathBuf>,
    rules: PathBuf,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let text = read_input(input)?;
    let checker = checker_from_paths_for_text(
        rules,
        morph_lexicon,
        !no_curated_morph_supplement,
        &text,
    )?;
    let mut options = check_options(selection, suppressions)?;
    options.collect_timings = true;
    options.execution_strategy = execution_strategy;
    options.debug = DebugOptions::enabled();
    let result = checker.check_with_options(&text, &options)?;

    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
