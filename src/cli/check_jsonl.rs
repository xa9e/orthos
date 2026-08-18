const CHECK_JSONL_PROTOCOL_VERSION: u32 = 1;
const CHECK_JSONL_ERROR_INVALID_JSON: &str = "invalid_json";
const CHECK_JSONL_ERROR_INVALID_UTF8: &str = "invalid_utf8";
const CHECK_JSONL_ERROR_INVALID_REQUEST: &str = "invalid_request";
const CHECK_JSONL_ERROR_UNSUPPORTED_VERSION: &str = "unsupported_version";
const CHECK_JSONL_ERROR_REQUEST_TOO_LARGE: &str = "request_too_large";
const CHECK_JSONL_ERROR_CHECK_FAILED: &str = "check_failed";
const CHECK_JSONL_ERROR_CODES: [&str; 6] = [
    CHECK_JSONL_ERROR_INVALID_JSON,
    CHECK_JSONL_ERROR_INVALID_UTF8,
    CHECK_JSONL_ERROR_INVALID_REQUEST,
    CHECK_JSONL_ERROR_UNSUPPORTED_VERSION,
    CHECK_JSONL_ERROR_REQUEST_TOO_LARGE,
    CHECK_JSONL_ERROR_CHECK_FAILED,
];
const DEFAULT_CHECK_JSONL_MAX_REQUEST_BYTES: usize = 4 * 1024 * 1024;
const DEFAULT_CHECK_JSONL_MAX_CACHED_MORPH_FORMS: usize = 250_000;

#[derive(Debug, Clone, clap::Args)]
struct CheckJsonlArgs {
    /// JSONL request file. If omitted, reads requests continuously from STDIN.
    input: Option<PathBuf>,
    #[arg(short, long, help = "Explicit YAML rule directory; otherwise checkout then embedded rules")]
    rules: Option<PathBuf>,
    #[arg(long, help = "Explicit morphology source; otherwise normal production/demo discovery")]
    morph_lexicon: Option<PathBuf>,
    /// Load only the explicitly supplied morphology source, without the built-in project supplement.
    #[arg(long, requires = "morph_lexicon")]
    no_curated_morph_supplement: bool,
    #[command(flatten)]
    selection: RuleSelectionArgs,
    #[command(flatten)]
    suppressions: SuppressionArgs,
    /// Execution strategy used inside each independent request.
    #[arg(long, value_enum, default_value = "serial")]
    execution_strategy: ExecutionStrategyArg,
    /// At EOF, exit 2 if any successful response contained this severity or higher.
    #[arg(long, value_enum, value_name = "SEVERITY")]
    fail_on: Option<SeverityArg>,
    /// Reject a JSONL payload larger than this many UTF-8 bytes; LF/CRLF delimiter bytes are excluded.
    #[arg(long, default_value_t = DEFAULT_CHECK_JSONL_MAX_REQUEST_BYTES, value_parser = parse_positive_usize)]
    max_request_bytes: usize,
    /// Bound cumulative production morphology forms retained by a long-lived stream.
    #[arg(long, default_value_t = DEFAULT_CHECK_JSONL_MAX_CACHED_MORPH_FORMS, value_parser = parse_positive_usize)]
    max_cached_morph_forms: usize,
    #[command(flatten)]
    morph_requirements: MorphRequirementArgs,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckJsonlRequest {
    version: u32,
    id: serde_json::Value,
    text: String,
}

fn check_jsonl_error(id: serde_json::Value, code: &str, message: impl std::fmt::Display) -> serde_json::Value {
    serde_json::json!({
        "version": CHECK_JSONL_PROTOCOL_VERSION,
        "id": id,
        "error": {
            "code": code,
            "message": message.to_string(),
        }
    })
}

fn check_jsonl_response(
    line: &str,
    backend: &mut CheckJsonlBackend,
    options: &CheckOptions,
    fail_threshold: Option<Severity>,
) -> (serde_json::Value, bool, bool) {
    let value: serde_json::Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return (
                check_jsonl_error(serde_json::Value::Null, CHECK_JSONL_ERROR_INVALID_JSON, error),
                true,
                false,
            );
        }
    };
    let correlation_id = value
        .get("id")
        .filter(|id| id.is_string() || id.is_number())
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let request: CheckJsonlRequest = match serde_json::from_value(value) {
        Ok(request) => request,
        Err(error) => {
            return (
                check_jsonl_error(correlation_id, CHECK_JSONL_ERROR_INVALID_REQUEST, error),
                true,
                false,
            );
        }
    };
    if !request.id.is_string() && !request.id.is_number() {
        return (
            check_jsonl_error(
                serde_json::Value::Null,
                CHECK_JSONL_ERROR_INVALID_REQUEST,
                "id must be a JSON string or number",
            ),
            true,
            false,
        );
    }
    if request.version != CHECK_JSONL_PROTOCOL_VERSION {
        return (
            check_jsonl_error(
                request.id,
                CHECK_JSONL_ERROR_UNSUPPORTED_VERSION,
                format!(
                    "expected protocol version {CHECK_JSONL_PROTOCOL_VERSION}, got {}",
                    request.version
                ),
            ),
            true,
            false,
        );
    }
    match backend.check(&request.text, options) {
        Ok(result) => {
            let threshold_reached = fail_threshold.is_some_and(|threshold| {
                result.issues().iter().any(|issue| issue.severity >= threshold)
            });
            (
                serde_json::json!({
                    "version": CHECK_JSONL_PROTOCOL_VERSION,
                    "id": request.id,
                    "issues": result.issues(),
                }),
                false,
                threshold_reached,
            )
        }
        Err(error) => (
            check_jsonl_error(request.id, CHECK_JSONL_ERROR_CHECK_FAILED, format!("{error:#}")),
            true,
            false,
        ),
    }
}

fn run_check_jsonl_reader(
    mut reader: impl std::io::BufRead,
    backend: &mut CheckJsonlBackend,
    options: &CheckOptions,
    max_request_bytes: usize,
    fail_threshold: Option<Severity>,
) -> Result<()> {
    let mut output = cli_stdout_buffered();
    let mut request_errors = 0usize;
    let mut findings_threshold_reached = false;
    while let Some(line) = read_bounded_utf8_line(&mut reader, max_request_bytes)? {
        let (response, failed, threshold_reached) = match line {
            BoundedUtf8Line::Text(line) => {
                check_jsonl_response(&line, backend, options, fail_threshold)
            }
            BoundedUtf8Line::TooLarge(actual) => (
                check_jsonl_error(
                    serde_json::Value::Null,
                    CHECK_JSONL_ERROR_REQUEST_TOO_LARGE,
                    format!("request is {actual} bytes; maximum is {max_request_bytes}"),
                ),
                true,
                false,
            ),
            BoundedUtf8Line::InvalidUtf8(error) => (
                check_jsonl_error(serde_json::Value::Null, CHECK_JSONL_ERROR_INVALID_UTF8, error),
                true,
                false,
            ),
        };
        request_errors += usize::from(failed);
        findings_threshold_reached |= threshold_reached;
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        flush_cli_output(&mut output);
    }
    if request_errors > 0 {
        anyhow::bail!("check-jsonl completed with {request_errors} request error(s)");
    }
    if findings_threshold_reached {
        flush_cli_stdout();
        io::stderr().flush().context("failed to flush STDERR")?;
        std::process::exit(2);
    }
    Ok(())
}

fn check_jsonl_cmd(args: CheckJsonlArgs) -> Result<()> {
    let include_curated_supplement = !args.no_curated_morph_supplement;
    args.morph_requirements
        .enforce(args.morph_lexicon.clone(), include_curated_supplement)?;
    let corpus = load_rules_corpus(&resolve_rules_source(args.rules))?;
    let mut options = check_options(args.selection, args.suppressions)?;
    options.execution_strategy = args.execution_strategy.into();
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
            .with_context(|| format!("failed to read check-jsonl input {}", path.display()))?;
        return run_check_jsonl_reader(
            io::BufReader::new(file),
            &mut backend,
            &options,
            args.max_request_bytes,
            fail_threshold,
        );
    }
    let stdin = io::stdin();
    run_check_jsonl_reader(
        stdin.lock(),
        &mut backend,
        &options,
        args.max_request_bytes,
        fail_threshold,
    )
}
