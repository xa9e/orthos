MAX_EXACT_EXPECTATION_MISMATCHES = 20


def exact_expected_rule_ids(record: MappingLike) -> tuple[str, ...] | None:
    metadata = record.get("metadata")
    if not isinstance(metadata, Mapping) or "expected_rule_ids" not in metadata:
        return None
    raw = metadata["expected_rule_ids"]
    if not isinstance(raw, list) or any(not isinstance(item, str) for item in raw):
        record_id = clean_text(record.get("id"))
        raise ValueError(f"record {record_id!r}: metadata.expected_rule_ids must be a list of strings")
    return tuple(sorted({clean_text(item) for item in raw if clean_text(item)}))


def exact_rule_expectation_report(
    records: Sequence[MappingLike], results: Sequence[CheckResult]
) -> dict[str, Any] | None:
    evaluated = 0
    clean_controls = 0
    clean_controls_with_diagnostics = 0
    expected_total = 0
    hit_total = 0
    unexpected_total = 0
    fully_matched = 0
    mismatches: list[dict[str, Any]] = []

    for record, result in zip(records, results):
        expected_values = exact_expected_rule_ids(record)
        if expected_values is None:
            continue
        evaluated += 1
        expected = set(expected_values)
        fired = {clean_text(rule_id) for rule_id in result.rule_ids if clean_text(rule_id)}
        hits = expected & fired
        missing = expected - fired
        unexpected = fired - expected

        expected_total += len(expected)
        hit_total += len(hits)
        unexpected_total += len(unexpected)
        if not expected:
            clean_controls += 1
            if fired:
                clean_controls_with_diagnostics += 1
        if not missing and not unexpected:
            fully_matched += 1
        elif len(mismatches) < MAX_EXACT_EXPECTATION_MISMATCHES:
            mismatches.append(
                {
                    "id": clean_text(record.get("id")),
                    "dataset": clean_text(record.get("dataset")),
                    "text": truncate_text(str(record.get("input", ""))),
                    "expected_rule_ids": sorted(expected),
                    "fired_rule_ids": sorted(fired),
                    "missing_rule_ids": sorted(missing),
                    "unexpected_rule_ids": sorted(unexpected),
                }
            )

    if not evaluated:
        return None

    recall = rate(hit_total, expected_total) if expected_total else None
    precision_denominator = hit_total + unexpected_total
    precision = rate(hit_total, precision_denominator) if precision_denominator else None
    return {
        "evaluated_records": evaluated,
        "clean_control_records": clean_controls,
        "expected_rule_occurrences": expected_total,
        "hit_rule_occurrences": hit_total,
        "missing_rule_occurrences": expected_total - hit_total,
        "unexpected_rule_occurrences": unexpected_total,
        "rule_recall": rounded_or_none(recall),
        "rule_precision": rounded_or_none(precision),
        "rule_f0_5": rounded_or_none(fbeta(precision, recall, beta=0.5)),
        "fully_matched_records": fully_matched,
        "fully_matched_record_rate": rounded_or_none(rate(fully_matched, evaluated)),
        "clean_controls_with_diagnostics": clean_controls_with_diagnostics,
        "clean_control_false_positive_rate": rounded_or_none(
            rate(clean_controls_with_diagnostics, clean_controls)
        )
        if clean_controls
        else None,
        "mismatches": mismatches,
    }
