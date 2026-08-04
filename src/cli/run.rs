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
        Command::CompileLexicon {
            input,
            output,
            sorted_tsv,
        } => compile_lexicon_cmd(input, output, sorted_tsv),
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
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    let text = read_input(input)?;
    let checker = checker_from_paths_for_text(
        rules,
        morph_lexicon,
        !no_curated_morph_supplement,
        &text,
    )?;
    let mut options = check_options(selection, suppressions);
    options.collect_timings = timings;
    options.execution_strategy = execution_strategy;
    let result = checker.check_with_options(&text, &options)?;

    match format {
        Format::Json => println!("{}", serde_json::to_string_pretty(&result.issues)?),
        Format::Human => print_human_issues(&result.issues),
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
    let mut options = check_options(selection, suppressions);
    options.execution_strategy = execution_strategy;

    let stdout = std::io::stdout();
    let mut output = std::io::BufWriter::new(stdout.lock());
    for line in text.split_terminator('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let result = checker.check_with_options(line, &options)?;
        serde_json::to_writer(&mut output, &result.issues)?;
        std::io::Write::write_all(&mut output, b"\n")?;
    }
    std::io::Write::flush(&mut output)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn fix_cmd(
    input: Option<PathBuf>,
    rules: PathBuf,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    output: Option<PathBuf>,
    in_place: bool,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
) -> Result<()> {
    if in_place && input.is_none() {
        anyhow::bail!("--in-place requires an input file path");
    }

    let input_path = input.clone();
    let text = read_input(input)?;
    let corpus = Corpus::load_dir(&rules)?;
    let fix_rules = corpus.rules.clone();
    let forms = morph_forms_for_text(&text);
    let checker = checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        !no_curated_morph_supplement,
        Some(&forms),
    )?;
    let mut options = check_options(selection, suppressions);
    options.execution_strategy = execution_strategy;
    let checked = checker.check_with_options(&text, &options)?;
    let planned = apply_verified_issue_replacements(&text, &checked.issues, fix_rules.iter());
    let fixed = retain_postcondition_safe_fixes(
        &text,
        &checked.issues,
        planned,
        |candidate| Ok(checker.check_with_options(candidate, &options)?.issues),
    )?;

    if in_place {
        let path = input_path.as_ref().expect("validated input path");
        if fixed.text != text {
            write_text_atomic(path, &fixed.text, Some(path))?;
        }
    } else if let Some(path) = output.as_ref() {
        let preserve_from = input_path.as_deref().filter(|input| *input == path.as_path());
        write_text_atomic(path, &fixed.text, preserve_from)?;
    } else {
        print!("{}", fixed.text);
        io::stdout().flush().context("failed to flush STDOUT")?;
    }

    print_fix_summary(&fixed);
    Ok(())
}

fn write_text_atomic(
    path: &std::path::Path,
    text: &str,
    preserve_permissions_from: Option<&std::path::Path>,
) -> Result<()> {
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| std::path::Path::new("."));
    let file_name = path
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("output path has no file name: {}", path.display()))?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp_path = parent.join(format!(
        ".{}.orthos.{}.{}.tmp",
        file_name.to_string_lossy(),
        std::process::id(),
        nonce
    ));

    let write_result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .with_context(|| format!("failed to create temporary output {}", temp_path.display()))?;
        file.write_all(text.as_bytes())
            .with_context(|| format!("failed to write temporary output {}", temp_path.display()))?;
        if let Some(source) = preserve_permissions_from {
            let permissions = fs::metadata(source)
                .with_context(|| format!("failed to stat {}", source.display()))?
                .permissions();
            file.set_permissions(permissions).with_context(|| {
                format!("failed to preserve permissions on {}", temp_path.display())
            })?;
        }
        file.sync_all()
            .with_context(|| format!("failed to sync temporary output {}", temp_path.display()))?;
        drop(file);
        fs::rename(&temp_path, path).with_context(|| {
            format!(
                "failed to atomically replace {} with {}",
                path.display(),
                temp_path.display()
            )
        })?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result
}

fn print_fix_summary(fixed: &orthos::FixResult) {
    let missing = fixed
        .skipped
        .iter()
        .filter(|item| item.reason == FixSkipReason::MissingReplacement)
        .count();
    let insufficient_confidence = fixed
        .skipped
        .iter()
        .filter(|item| item.reason == FixSkipReason::InsufficientConfidence)
        .count();
    let conflicts = fixed
        .skipped
        .iter()
        .filter(|item| item.reason == FixSkipReason::Overlap)
        .count();
    let postcondition_failed = fixed
        .skipped
        .iter()
        .filter(|item| item.reason == FixSkipReason::PostconditionFailed)
        .count();
    let rejected = fixed.skipped.len().saturating_sub(
        missing + insufficient_confidence + conflicts + postcondition_failed,
    );
    eprintln!(
        "Applied {} verified fixes; skipped {} diagnostics without replacements, {} below the auto-fix confidence policy, {} overlapping edits, {} failed postcondition checks, {} invalid/no-op/duplicate edits.",
        fixed.applied.len(),
        missing,
        insufficient_confidence,
        conflicts,
        postcondition_failed,
        rejected
    );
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
    let mut options = check_options(selection, suppressions);
    options.collect_timings = true;
    options.execution_strategy = execution_strategy;
    options.debug = DebugOptions::enabled();
    let result = checker.check_with_options(&text, &options)?;

    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

fn compile_lexicon_cmd(input: PathBuf, output: PathBuf, sorted_tsv: bool) -> Result<()> {
    if input == output {
        anyhow::bail!("input and output cache paths must differ");
    }
    let binary_input = input.extension().is_some_and(|extension| extension == "bincache");
    if sorted_tsv {
        if binary_input {
            anyhow::bail!("--sorted-tsv accepts a TSV input, not a binary cache");
        }
        eprintln!("Streaming sorted TSV lexicon from {}...", input.display());
        let (form_groups, analyses) =
            MorphLexicon::compile_sorted_tsv_cache(&input, &output)?;
        eprintln!(
            "Wrote {analyses} analyses in {form_groups} form groups to {}.",
            output.display()
        );
        return Ok(());
    }
    eprintln!(
        "Loading {} lexicon from {}...",
        if binary_input { "binary" } else { "TSV" },
        input.display()
    );
    let lexicon = if binary_input {
        MorphLexicon::load_cache(&input)?
    } else {
        MorphLexicon::load_tsv(&input)?
    };
    eprintln!(
        "Loaded {} entries, writing current-format cache to {}...",
        lexicon.len(),
        output.display()
    );
    lexicon.save_cache(&output)?;
    eprintln!("Done.");
    Ok(())
}

#[cfg(test)]
mod compile_lexicon_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("orthos-{name}-{}-{nanos}.bincache", std::process::id()))
    }

    #[test]
    fn compile_lexicon_upgrades_binary_cache_to_current_format() {
        let input = temp_path("compile-input");
        let output = temp_path("compile-output");
        let lexicon = MorphLexicon::parse_tsv(
            "колёса\tколесо\tNOUN\tgender=neut|number=plur|case=nom\n\
             колеса\tколесо\tNOUN\tgender=neut|number=sing|case=gen\n",
        );
        lexicon.save_cache(&input).unwrap();

        compile_lexicon_cmd(input.clone(), output.clone(), false).unwrap();

        assert_eq!(&fs::read(&output).unwrap()[..4], b"RLM2");
        let upgraded = MorphLexicon::load_cache(&output).unwrap();
        assert_eq!(upgraded.analyze("Колеса").len(), 2);
        assert!(compile_lexicon_cmd(output.clone(), output.clone(), false).is_err());

        let _ = fs::remove_file(input);
        let _ = fs::remove_file(output);
    }

    #[test]
    fn compile_lexicon_streams_sorted_tsv_and_rejects_unsorted_input() {
        let input = temp_path("sorted-input").with_extension("tsv");
        let output = temp_path("sorted-output");
        fs::write(
            &input,
            "form\tlemma\tpos\tfeatures\tlemma_id\tparadigm_id\tsource_id\tstress\n\
             арбуз\tарбуз\tNOUN\tgender=masc|number=sing|case=nom\tlemma:watermelon\tparadigm:watermelon\tfixture\t\n\
             колеса\tколесо\tNOUN\tgender=neut|number=sing|case=gen\tlemma:wheel\tparadigm:wheel\tfixture\t\n\
             колёса\tколесо\tNOUN\tgender=neut|number=plur|case=nom\tlemma:wheel\tparadigm:wheel\tfixture\t\n",
        )
        .unwrap();

        compile_lexicon_cmd(input.clone(), output.clone(), true).unwrap();

        assert_eq!(&fs::read(&output).unwrap()[..4], b"RLM2");
        let compiled = MorphLexicon::load_cache(&output).unwrap();
        assert_eq!(compiled.len(), 3);
        assert_eq!(compiled.analyze("Колеса").len(), 2);
        assert!(compiled.analyze("form").is_empty());

        let unsorted = temp_path("unsorted-input").with_extension("tsv");
        fs::write(
            &unsorted,
            "ягода\tягода\tNOUN\tcase=nom\nарбуз\tарбуз\tNOUN\tcase=nom\n",
        )
        .unwrap();
        assert!(compile_lexicon_cmd(unsorted.clone(), output.clone(), true).is_err());

        let _ = fs::remove_file(input);
        let _ = fs::remove_file(unsorted);
        let _ = fs::remove_file(output);
    }
}
