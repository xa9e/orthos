#[derive(Debug, Clone, Eq, PartialEq)]
enum FixDestination {
    InPlace(PathBuf),
    File(PathBuf),
    Stdout,
}

impl FixDestination {
    fn validate_write_target(&self) -> Result<()> {
        let path = match self {
            Self::InPlace(path) | Self::File(path) => path,
            Self::Stdout => return Ok(()),
        };
        validate_atomic_write_target(path)
    }

    fn resolve(
        input: Option<&PathBuf>,
        output: Option<&PathBuf>,
        in_place: bool,
    ) -> Result<Self> {
        if in_place {
            let Some(path) = input else {
                anyhow::bail!("--in-place requires an input file path");
            };
            return Ok(Self::InPlace(path.clone()));
        }
        if let Some(path) = output {
            // A relative input and an absolute output can name the same file.
            if let Some(source) = input
                && (source == path
                    || matches!((fs::canonicalize(source), fs::canonicalize(path)),
                        (Ok(left), Ok(right)) if left == right))
            {
                return Ok(Self::InPlace(path.clone()));
            }
            return Ok(Self::File(path.clone()));
        }
        Ok(Self::Stdout)
    }
}

fn validate_atomic_write_target(path: &std::path::Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => anyhow::bail!(
            "refusing to atomically replace symbolic link {}; choose the real file path explicitly",
            path.display()
        ),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err)
            .with_context(|| format!("failed to inspect output path {}", path.display())),
    }
}

struct FixCommandArgs {
    input: Option<PathBuf>,
    rules: RuleCorpusSource,
    morph_lexicon: Option<PathBuf>,
    no_curated_morph_supplement: bool,
    morph_requirements: MorphRequirementArgs,
    output: Option<PathBuf>,
    in_place: bool,
    format: FixFormat,
    quiet: bool,
    fail_on_changes: bool,
    selection: RuleSelectionArgs,
    suppressions: SuppressionArgs,
    execution_strategy: ExecutionStrategy,
}

fn fix_cmd(args: FixCommandArgs) -> Result<()> {
    let FixCommandArgs {
        input,
        rules,
        morph_lexicon,
        no_curated_morph_supplement,
        morph_requirements,
        output,
        in_place,
        format,
        quiet,
        fail_on_changes,
        selection,
        suppressions,
        execution_strategy,
    } = args;
    morph_requirements.enforce(
        morph_lexicon.clone(),
        !no_curated_morph_supplement,
    )?;
    if format == FixFormat::Json && (output.is_some() || in_place) {
        anyhow::bail!(
            "fix --format json is an in-memory machine result and cannot be combined with --output/--in-place; use fix-tree --format jsonl for machine-readable file writes"
        );
    }
    let destination = FixDestination::resolve(input.as_ref(), output.as_ref(), in_place)?;
    destination.validate_write_target()?;
    let text = read_input(input)?;
    let corpus = load_rules_corpus(&rules)?;
    let mut options = check_options(selection, suppressions)?;
    options.execution_strategy = execution_strategy;
    validate_check_options(&corpus, &options)?;
    let forms = morph_forms_for_text(&text);
    let checker = checker_from_corpus_and_morph(
        corpus,
        morph_lexicon,
        !no_curated_morph_supplement,
        Some(&forms),
    )?;
    let checked = checker.check_with_options(&text, &options)?;
    let planned = apply_verified_issue_replacements(&text, checked.checked_issues());
    let fixed = retain_postcondition_safe_fix_closure(
        &text,
        &checked,
        planned,
        |candidate| checker.check_with_options(candidate, &options),
    )?;

    if format == FixFormat::Json {
        let value = serde_json::json!({
            "changed": fixed.text() != text,
            "source_sha256": sha256_text(&text),
            "result_sha256": sha256_text(fixed.text()),
            "text": fixed.text(),
            "applied_fixes": fixed.applied_count(),
            "stages": fixed.stage_count(),
            "stage_fixes": fix_stage_rows(&fixed),
            "skipped": fixed.skipped(),
        });
        outln!("{}", serde_json::to_string_pretty(&value)?);
        flush_cli_stdout();
    } else {
        match destination {
            FixDestination::InPlace(path) => {
                if fixed.text() != text {
                    write_text_atomic(&path, fixed.text(), Some(&text))?;
                }
            }
            FixDestination::File(path) => write_text_atomic(&path, fixed.text(), None)?,
            FixDestination::Stdout => {
                out!("{}", fixed.text());
                flush_cli_stdout();
            }
        }
    }

    if !quiet {
        print_fix_summary(&fixed);
    }
    if fail_on_changes && fixed.text() != text {
        flush_cli_stdout();
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }
    Ok(())
}

fn write_text_atomic(
    path: &std::path::Path,
    text: &str,
    expected_source: Option<&str>,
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
        if expected_source.is_some() {
            let permissions = fs::metadata(path)
                .with_context(|| format!("failed to stat {}", path.display()))?
                .permissions();
            file.set_permissions(permissions).with_context(|| {
                format!("failed to preserve permissions on {}", temp_path.display())
            })?;
        }
        file.sync_all()
            .with_context(|| format!("failed to sync temporary output {}", temp_path.display()))?;
        drop(file);
        // Optimistic check after syncing the temporary file. This narrows the
        // edit window, but comparison and rename are not one atomic operation.
        if let Some(source) = expected_source {
            ensure_source_unchanged(path, source)?;
        }
        fs::rename(&temp_path, path).with_context(|| {
            format!(
                "failed to atomically replace {} with {}",
                path.display(),
                temp_path.display()
            )
        })?;
        sync_parent_directory(parent)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result
}

fn sync_parent_directory(parent: &std::path::Path) -> Result<()> {
    #[cfg(unix)]
    {
        fs::File::open(parent)
            .with_context(|| format!("failed to open output directory {} for sync", parent.display()))?
            .sync_all()
            .with_context(|| format!("failed to sync output directory {}", parent.display()))?;
    }
    Ok(())
}

fn print_fix_summary(fixed: &orthos::PostconditionSafeFixClosure) {
    let missing = fixed
        .skipped()
        .iter()
        .filter(|item| item.reason == FixSkipReason::MissingReplacement)
        .count();
    let insufficient_confidence = fixed
        .skipped()
        .iter()
        .filter(|item| item.reason == FixSkipReason::InsufficientConfidence)
        .count();
    let conflicts = fixed
        .skipped()
        .iter()
        .filter(|item| item.reason == FixSkipReason::Overlap)
        .count();
    let postcondition_failed = fixed
        .skipped()
        .iter()
        .filter(|item| item.reason == FixSkipReason::PostconditionFailed)
        .count();
    let rejected = fixed.skipped().len().saturating_sub(
        missing + insufficient_confidence + conflicts + postcondition_failed,
    );
    eprintln!(
        "Applied {} verified fixes; skipped {} diagnostics without replacements, {} below the auto-fix confidence policy, {} overlapping edits, {} failed postcondition checks, {} invalid/no-op/duplicate edits.",
        fixed.applied_count(),
        missing,
        insufficient_confidence,
        conflicts,
        postcondition_failed,
        rejected
    );
}

#[cfg(test)]
mod fix_destination_tests {
    use super::*;

    #[test]
    fn destination_resolves_weak_cli_state_once() {
        let input = PathBuf::from("input.txt");
        let output = PathBuf::from("output.txt");

        assert_eq!(
            FixDestination::resolve(Some(&input), None, true).unwrap(),
            FixDestination::InPlace(input.clone())
        );
        assert_eq!(
            FixDestination::resolve(Some(&input), Some(&output), false).unwrap(),
            FixDestination::File(output)
        );
        assert_eq!(
            FixDestination::resolve(None, None, false).unwrap(),
            FixDestination::Stdout
        );
        assert!(FixDestination::resolve(None, None, true).is_err());
    }

    #[test]
    fn destination_preserves_metadata_when_output_replaces_input() {
        let input = PathBuf::from("same.txt");
        assert_eq!(
            FixDestination::resolve(Some(&input), Some(&input), false).unwrap(),
            FixDestination::InPlace(input)
        );
    }
}
