def run_checker_on_text(text: str, args: argparse.Namespace, runtime: RuntimeStats) -> list[dict[str, Any]]:
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", suffix=".txt", delete=False) as tmp:
        tmp.write(text)
        tmp_path = Path(tmp.name)
    try:
        cmd = checker_command_for_file(tmp_path, args)
        started = time.perf_counter()
        proc = subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True, check=False)
        runtime.observe_checker_call(time.perf_counter() - started)
        if proc.returncode != 0:
            raise RuntimeError(
                "checker command failed\n"
                f"command: {shell_join(cmd)}\n"
                f"stdout:\n{proc.stdout}\n"
                f"stderr:\n{proc.stderr}"
            )
        try:
            payload = json.loads(proc.stdout or "[]")
        except json.JSONDecodeError as exc:
            raise RuntimeError(
                "checker returned invalid JSON\n"
                f"command: {shell_join(cmd)}\n"
                f"stdout:\n{proc.stdout}\n"
                f"stderr:\n{proc.stderr}"
            ) from exc
        if not isinstance(payload, list):
            raise RuntimeError(f"checker returned {type(payload).__name__}, expected JSON array")
        return [issue for issue in payload if isinstance(issue, dict)]
    finally:
        try:
            os.unlink(tmp_path)
        except FileNotFoundError:
            pass


def one_line(text: str) -> str:
    # Preserve leading/trailing spaces: whitespace diagnostics are part of the benchmark surface.
    return str(text).replace("\r", " ").replace("\n", " ").replace("\t", " ")


def token_count(text: str) -> int:
    return len(re.findall(r"\S+", text))


def document_text(value: Any) -> str:
    """Return document surface text without collapsing whitespace or line structure."""
    return "" if value is None else str(value)


def primary_target(record: MappingLike) -> str:
    if "correction" in record:
        return document_text(record.get("correction"))
    targets = record.get("targets") or []
    if isinstance(targets, list) and targets:
        return document_text(targets[0])
    return ""


def expected_dirty(record: MappingLike, target: str) -> bool:
    """Return whether a source record is expected to contain at least one issue.

    A corrected target equal to the input is treated as a clean control even if a
    broad dataset label is present. Without a target, edit/label metadata is the
    only available weak signal.
    """

    input_text = document_text(record.get("input"))
    if "correction" in record or target:
        return target != input_text
    return bool(record.get("edits") or record.get("labels"))


def compact_issue(issue: MappingLike) -> dict[str, Any]:
    compact: dict[str, Any] = {}
    for key in (
        "rule_id",
        "severity",
        "message",
        "start",
        "end",
        "span",
        "excerpt",
        "replacement",
    ):
        if key in issue and issue[key] not in (None, ""):
            compact[key] = issue[key]

    proof = issue.get("proof")
    if isinstance(proof, dict):
        compact_proof: dict[str, Any] = {}
        for key in ("kind", "confidence", "conflict", "blockers"):
            if key in proof and proof[key] not in (None, "", []):
                compact_proof[key] = proof[key]
        facts = proof.get("facts")
        if isinstance(facts, list):
            compact_facts = []
            for fact in facts[:8]:
                if not isinstance(fact, dict):
                    continue
                compact_fact = {
                    key: fact[key]
                    for key in ("key", "value", "span")
                    if key in fact and fact[key] not in (None, "")
                }
                if compact_fact:
                    compact_facts.append(compact_fact)
            if compact_facts:
                compact_proof["facts"] = compact_facts
        if compact_proof:
            compact["proof"] = compact_proof

    if "rule_id" not in compact:
        compact["rule_id"] = clean_text(issue.get("rule_id"))
    return compact


def summarize_issues(issues: Iterable[MappingLike]) -> CheckResult:
    compact = tuple(compact_issue(issue) for issue in issues)
    rule_ids = tuple(clean_text(issue.get("rule_id")) for issue in compact if clean_text(issue.get("rule_id")))
    return CheckResult(issue_count=len(rule_ids), rule_ids=rule_ids, issues=compact)


def run_checker_on_lines(texts: Sequence[str], args: argparse.Namespace, runtime: RuntimeStats) -> list[list[dict[str, Any]]]:
    if not texts:
        return []
    if any("\n" in text or "\r" in text for text in texts):
        raise ValueError("run_checker_on_lines accepts single-line documents only")
    with tempfile.NamedTemporaryFile("w", suffix=".txt", encoding="utf-8", delete=False) as tmp:
        # Tabs and leading/trailing spaces are part of the diagnostic surface;
        # only the newline itself is reserved as the document separator.
        tmp.write("\n".join(texts))
        tmp.write("\n")
        tmp_path = Path(tmp.name)
    try:
        command = checker_command_for_lines_file(tmp_path, args)
        started = time.perf_counter()
        completed = subprocess.run(command, capture_output=True, text=True, cwd=ROOT)
        runtime.observe_checker_call(time.perf_counter() - started)
        if completed.returncode != 0:
            raise RuntimeError(
                "checker failed: "
                + shell_join(command)
                + "\nstdout:\n"
                + completed.stdout
                + "\nstderr:\n"
                + completed.stderr
            )
        output_lines = completed.stdout.splitlines()
        if len(output_lines) != len(texts):
            raise RuntimeError(
                f"check-lines returned {len(output_lines)} rows for {len(texts)} input records"
            )
        rows: list[list[dict[str, Any]]] = []
        for index, raw in enumerate(output_lines, 1):
            payload = json.loads(raw)
            if not isinstance(payload, list):
                raise RuntimeError(f"check-lines row {index} is not a JSON array")
            rows.append(payload)
        return rows
    finally:
        tmp_path.unlink(missing_ok=True)

def run_checker_on_jsonl(
    texts: Sequence[str], args: argparse.Namespace, runtime: RuntimeStats
) -> list[list[dict[str, Any]]]:
    if not texts:
        return []
    requests = "".join(
        json.dumps({"version": 1, "id": index, "text": text}, ensure_ascii=False) + "\n"
        for index, text in enumerate(texts)
    )
    command = checker_command_for_jsonl(args)
    started = time.perf_counter()
    completed = subprocess.run(
        command,
        input=requests,
        capture_output=True,
        text=True,
        cwd=ROOT,
    )
    runtime.observe_checker_call(time.perf_counter() - started)
    if completed.returncode != 0:
        raise RuntimeError(
            "check-jsonl failed: "
            + shell_join(command)
            + "\nstdout:\n"
            + completed.stdout
            + "\nstderr:\n"
            + completed.stderr
        )
    output_lines = completed.stdout.splitlines()
    if len(output_lines) != len(texts):
        raise RuntimeError(
            f"check-jsonl returned {len(output_lines)} rows for {len(texts)} input records"
        )
    rows: list[list[dict[str, Any]]] = []
    for index, raw in enumerate(output_lines):
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError as error:
            raise RuntimeError(f"check-jsonl row {index + 1} is not valid JSON") from error
        if not isinstance(payload, dict):
            raise RuntimeError(f"check-jsonl row {index + 1} is not a JSON object")
        if payload.get("version") != 1 or payload.get("id") != index:
            raise RuntimeError(
                f"check-jsonl row {index + 1} has mismatched version/id: "
                f"version={payload.get('version')!r} id={payload.get('id')!r}"
            )
        if "error" in payload:
            raise RuntimeError(f"check-jsonl row {index + 1} returned error: {payload['error']}")
        issues = payload.get("issues")
        if not isinstance(issues, list):
            raise RuntimeError(f"check-jsonl row {index + 1} has no JSON issue array")
        rows.append([issue for issue in issues if isinstance(issue, dict)])
    return rows
