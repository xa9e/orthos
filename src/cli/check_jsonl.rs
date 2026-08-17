const CHECK_JSONL_PROTOCOL_VERSION: u32 = 1;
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
    /// Reject a physical JSONL request line larger than this many bytes.
    #[arg(long, default_value_t = DEFAULT_CHECK_JSONL_MAX_REQUEST_BYTES, value_parser = parse_positive_usize)]
    max_request_bytes: usize,
    /// Bound cumulative production morphology forms retained by a long-lived stream.
    #[arg(long, default_value_t = DEFAULT_CHECK_JSONL_MAX_CACHED_MORPH_FORMS, value_parser = parse_positive_usize)]
    max_cached_morph_forms: usize,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckJsonlRequest {
    version: u32,
    id: serde_json::Value,
    text: String,
}

enum BoundedJsonlLine {
    Text(String),
    TooLarge(usize),
    InvalidUtf8(std::string::FromUtf8Error),
}

fn read_bounded_jsonl_line(
    reader: &mut impl std::io::BufRead,
    max_bytes: usize,
) -> io::Result<Option<BoundedJsonlLine>> {
    let mut bytes = Vec::with_capacity(max_bytes.min(8 * 1024));
    let mut total_bytes = 0usize;
    let mut too_large = false;
    let mut saw_any = false;
    loop {
        let buffer = reader.fill_buf()?;
        if buffer.is_empty() {
            if !saw_any {
                return Ok(None);
            }
            break;
        }
        saw_any = true;
        let newline = buffer.iter().position(|byte| *byte == b'\n');
        let chunk_len = newline.unwrap_or(buffer.len());
        total_bytes = total_bytes.saturating_add(chunk_len);
        if !too_large {
            if total_bytes > max_bytes {
                too_large = true;
                bytes.clear();
            } else {
                bytes.extend_from_slice(&buffer[..chunk_len]);
            }
        }
        reader.consume(chunk_len + usize::from(newline.is_some()));
        if newline.is_some() {
            break;
        }
    }
    if too_large {
        return Ok(Some(BoundedJsonlLine::TooLarge(total_bytes)));
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    Ok(Some(match String::from_utf8(bytes) {
        Ok(text) => BoundedJsonlLine::Text(text),
        Err(error) => BoundedJsonlLine::InvalidUtf8(error),
    }))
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
) -> (serde_json::Value, bool) {
    let request: CheckJsonlRequest = match serde_json::from_str(line) {
        Ok(request) => request,
        Err(error) => {
            return (
                check_jsonl_error(serde_json::Value::Null, "invalid_json", error),
                true,
            );
        }
    };
    if request.version != CHECK_JSONL_PROTOCOL_VERSION {
        return (
            check_jsonl_error(
                request.id,
                "unsupported_version",
                format!(
                    "expected protocol version {CHECK_JSONL_PROTOCOL_VERSION}, got {}",
                    request.version
                ),
            ),
            true,
        );
    }
    if !request.id.is_string() && !request.id.is_number() {
        return (
            check_jsonl_error(
                serde_json::Value::Null,
                "invalid_request",
                "id must be a JSON string or number",
            ),
            true,
        );
    }
    match backend.check(&request.text, options) {
        Ok(result) => (
            serde_json::json!({
                "version": CHECK_JSONL_PROTOCOL_VERSION,
                "id": request.id,
                "issues": result.issues(),
            }),
            false,
        ),
        Err(error) => (
            check_jsonl_error(request.id, "check_failed", format!("{error:#}")),
            true,
        ),
    }
}

fn run_check_jsonl_reader(
    mut reader: impl std::io::BufRead,
    backend: &mut CheckJsonlBackend,
    options: &CheckOptions,
    max_request_bytes: usize,
) -> Result<()> {
    let mut output = cli_stdout_buffered();
    let mut request_errors = 0usize;
    while let Some(line) = read_bounded_jsonl_line(&mut reader, max_request_bytes)? {
        let (response, failed) = match line {
            BoundedJsonlLine::Text(line) => check_jsonl_response(&line, backend, options),
            BoundedJsonlLine::TooLarge(actual) => (
                check_jsonl_error(
                    serde_json::Value::Null,
                    "request_too_large",
                    format!("request is {actual} bytes; maximum is {max_request_bytes}"),
                ),
                true,
            ),
            BoundedJsonlLine::InvalidUtf8(error) => (
                check_jsonl_error(serde_json::Value::Null, "invalid_utf8", error),
                true,
            ),
        };
        request_errors += usize::from(failed);
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        flush_cli_output(&mut output);
    }
    if request_errors > 0 {
        anyhow::bail!("check-jsonl completed with {request_errors} request error(s)");
    }
    Ok(())
}

fn check_jsonl_cmd(args: CheckJsonlArgs) -> Result<()> {
    let corpus = load_rules_corpus(&resolve_rules_source(args.rules))?;
    let mut options = check_options(args.selection, args.suppressions)?;
    options.execution_strategy = args.execution_strategy.into();
    validate_check_options(&corpus, &options)?;
    let mut backend = CheckJsonlBackend::new(
        corpus,
        args.morph_lexicon,
        !args.no_curated_morph_supplement,
        args.max_cached_morph_forms,
    )?;

    if let Some(path) = args.input {
        let file = fs::File::open(&path)
            .with_context(|| format!("failed to read check-jsonl input {}", path.display()))?;
        return run_check_jsonl_reader(
            io::BufReader::new(file),
            &mut backend,
            &options,
            args.max_request_bytes,
        );
    }
    let stdin = io::stdin();
    run_check_jsonl_reader(
        stdin.lock(),
        &mut backend,
        &options,
        args.max_request_bytes,
    )
}
