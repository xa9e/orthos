AUDIT_VERDICTS = ("source_error", "false_positive", "needs_review")


@dataclass(frozen=True)
class AuditExpectation:
    record_id: str
    rule_id: str
    verdict: str
    note: str


def load_audit_expectations(path: Path | None) -> dict[tuple[str, str], AuditExpectation]:
    if path is None:
        return {}
    expectations: dict[tuple[str, str], AuditExpectation] = {}
    for line_number, raw_line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        columns = raw_line.split("\t")
        if len(columns) != 4:
            raise ValueError(
                f"{path}:{line_number}: expected 4 tab-separated columns, got {len(columns)}"
            )
        record_id, rule_id, verdict, note = (clean_text(column) for column in columns)
        if not record_id or not rule_id or not note:
            raise ValueError(f"{path}:{line_number}: record_id, rule_id, and note must be non-empty")
        if verdict not in AUDIT_VERDICTS:
            raise ValueError(
                f"{path}:{line_number}: unknown verdict {verdict!r}; expected one of {AUDIT_VERDICTS}"
            )
        key = (record_id, rule_id)
        if key in expectations:
            raise ValueError(f"{path}:{line_number}: duplicate audit key {key!r}")
        expectations[key] = AuditExpectation(record_id, rule_id, verdict, note)
    return expectations


def diagnostic_audit_report(
    records: Sequence[MappingLike],
    results: Sequence[CheckResult],
    expectations: Mapping[tuple[str, str], AuditExpectation],
) -> dict[str, Any] | None:
    if not expectations:
        return None

    diagnostic_counts: Counter[str] = Counter()
    observed_keys: set[tuple[str, str]] = set()
    observed_examples: dict[str, list[dict[str, str]]] = defaultdict(list)
    for record, result in zip(records, results):
        record_id = clean_text(record.get("id"))
        for issue in result.issues:
            rule_id = clean_text(issue.get("rule_id"))
            key = (record_id, rule_id)
            expectation = expectations.get(key)
            verdict = expectation.verdict if expectation else "unaudited"
            diagnostic_counts[verdict] += 1
            if expectation:
                observed_keys.add(key)
                if len(observed_examples[verdict]) < 20:
                    observed_examples[verdict].append(
                        {
                            "record_id": record_id,
                            "rule_id": rule_id,
                            "note": expectation.note,
                        }
                    )

    missing = [
        {
            "record_id": expectation.record_id,
            "rule_id": expectation.rule_id,
            "verdict": expectation.verdict,
            "note": expectation.note,
        }
        for key, expectation in sorted(expectations.items())
        if key not in observed_keys
    ]
    counts = {verdict: diagnostic_counts.get(verdict, 0) for verdict in (*AUDIT_VERDICTS, "unaudited")}
    return {
        "expectation_count": len(expectations),
        "observed_expectation_count": len(observed_keys),
        "diagnostics_by_verdict": counts,
        "unaudited_diagnostics": counts["unaudited"],
        "missing_expectations": missing,
        "observed_examples_by_verdict": {
            verdict: observed_examples.get(verdict, []) for verdict in AUDIT_VERDICTS
        },
    }
