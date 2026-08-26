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
    domain_expected: Counter[str] = Counter()
    domain_hits: Counter[str] = Counter()
    domain_unexpected: Counter[str] = Counter()
    rule_expected: Counter[str] = Counter()
    rule_hits: Counter[str] = Counter()
    rule_unexpected: Counter[str] = Counter()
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
        domain_expected.update(rule_domain(rule_id) for rule_id in expected)
        domain_hits.update(rule_domain(rule_id) for rule_id in hits)
        domain_unexpected.update(rule_domain(rule_id) for rule_id in unexpected)
        rule_expected.update(expected)
        rule_hits.update(hits)
        rule_unexpected.update(unexpected)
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

    missing_total = expected_total - hit_total
    overall_metrics = binary_confusion_metrics(hit_total, unexpected_total, missing_total, None)

    def exact_breakdown(
        expected_counts: Counter[str],
        hit_counts: Counter[str],
        unexpected_counts: Counter[str],
        *,
        per_record_tn: bool,
    ) -> dict[str, dict[str, Any]]:
        report: dict[str, dict[str, Any]] = {}
        keys = sorted(set(expected_counts) | set(hit_counts) | set(unexpected_counts))
        for key in keys:
            expected_count = expected_counts[key]
            hit_count = hit_counts[key]
            missing_count = expected_count - hit_count
            unexpected_count = unexpected_counts[key]
            tn = evaluated - hit_count - missing_count - unexpected_count if per_record_tn else None
            metrics = binary_confusion_metrics(hit_count, unexpected_count, missing_count, tn)
            report[key] = {
                "expected_rule_occurrences": expected_count,
                "hit_rule_occurrences": hit_count,
                "missing_rule_occurrences": missing_count,
                "unexpected_rule_occurrences": unexpected_count,
                # Backwards-compatible aliases.
                "rule_recall": metrics["recall"],
                "rule_precision": metrics["precision"],
                "rule_f0_5": metrics["f0_5"],
                **metrics,
            }
        return report

    # Domain counters aggregate record-rule pairs, so a domain TN universe is not
    # defined here. For one concrete rule, every evaluated exact-contract record
    # is a binary opportunity and TN is therefore meaningful.
    by_domain = exact_breakdown(
        domain_expected, domain_hits, domain_unexpected, per_record_tn=False
    )
    by_rule = exact_breakdown(rule_expected, rule_hits, rule_unexpected, per_record_tn=True)
    return {
        "evaluated_records": evaluated,
        "clean_control_records": clean_controls,
        "metric_unit": "record_rule_pair",
        "expected_rule_occurrences": expected_total,
        "hit_rule_occurrences": hit_total,
        "missing_rule_occurrences": missing_total,
        "unexpected_rule_occurrences": unexpected_total,
        # Backwards-compatible aliases. Overall TN is undefined because the
        # benchmark does not enumerate a global universe of possible rule IDs.
        "rule_recall": overall_metrics["recall"],
        "rule_precision": overall_metrics["precision"],
        "rule_f0_5": overall_metrics["f0_5"],
        **overall_metrics,
        "fully_matched_records": fully_matched,
        "fully_matched_record_rate": rounded_or_none(rate(fully_matched, evaluated)),
        "by_domain": by_domain,
        "by_rule": by_rule,
        "clean_controls_with_diagnostics": clean_controls_with_diagnostics,
        "clean_control_false_positive_rate": rounded_or_none(
            rate(clean_controls_with_diagnostics, clean_controls)
        )
        if clean_controls
        else None,
        "mismatches": mismatches,
    }
