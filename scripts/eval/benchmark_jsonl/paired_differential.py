def paired_differential_evaluation(
    records: Sequence[MappingLike],
    source_results: Sequence[CheckResult],
    target_results: Sequence[CheckResult],
) -> tuple[dict[str, Any] | None, list[dict[str, Any]]]:
    paired_records = 0
    introduced_records = 0
    target_baseline_records = 0
    mapped_pairs = 0
    mapped_pair_hits = 0
    introduced_rule_counts: Counter[str] = Counter()
    target_baseline_rule_counts: Counter[str] = Counter()
    details: list[dict[str, Any]] = []

    for record, source, target in zip(records, source_results, target_results):
        metadata = record.get("metadata")
        if not isinstance(metadata, Mapping) or not metadata.get("paired_differential"):
            continue
        paired_records += 1
        source_counts = Counter(source.rule_ids)
        target_counts = Counter(target.rule_ids)
        introduced = source_counts - target_counts
        removed = target_counts - source_counts
        if introduced:
            introduced_records += 1
        if target_counts:
            target_baseline_records += 1
        introduced_rule_counts.update(introduced)
        target_baseline_rule_counts.update(target_counts)

        expected_rule_ids = _paired_expected_rule_ids(metadata)
        mapped_hit: bool | None = None
        if expected_rule_ids:
            mapped_pairs += 1
            mapped_hit = any(introduced.get(rule_id, 0) > 0 for rule_id in expected_rule_ids)
            mapped_pair_hits += int(mapped_hit)

        details.append(
            {
                "id": clean_text(record.get("id")),
                "dataset": clean_text(record.get("dataset")),
                "labels": labels_for_record(record),
                "input": truncate_text(str(record.get("input", ""))),
                "target": truncate_text(primary_target(record)),
                "source_rule_counts": dict(sorted(source_counts.items())),
                "target_rule_counts": dict(sorted(target_counts.items())),
                "introduced_rule_counts": dict(sorted(introduced.items())),
                "removed_rule_counts": dict(sorted(removed.items())),
                "expected_rule_ids_any_of": expected_rule_ids,
                "mapped_pair_hit": mapped_hit,
            }
        )

    if not paired_records:
        return None, []
    summary = {
        "paired_records": paired_records,
        "introduced_diagnostic_records": introduced_records,
        "introduced_diagnostic_record_rate": round(rate(introduced_records, paired_records), 6),
        "target_baseline_diagnostic_records": target_baseline_records,
        "target_baseline_diagnostic_record_rate": round(rate(target_baseline_records, paired_records), 6),
        "mapped_pairs": mapped_pairs,
        "mapped_pair_hits": mapped_pair_hits,
        "mapped_pair_misses": mapped_pairs - mapped_pair_hits,
        "mapped_pair_recall": rounded_or_none(rate(mapped_pair_hits, mapped_pairs)) if mapped_pairs else None,
        "introduced_issues_by_rule_id": dict(sorted(introduced_rule_counts.items())),
        "target_baseline_issues_by_rule_id": dict(sorted(target_baseline_rule_counts.items())),
    }
    return summary, details


def _paired_expected_rule_ids(metadata: MappingLike) -> list[str]:
    direct = metadata.get("orthos_rule_mapping")
    values: list[str] = []
    if isinstance(direct, list):
        values.extend(value for value in direct if isinstance(value, str) and value)
    expected_issues = metadata.get("expected_issues")
    if isinstance(expected_issues, list):
        for issue in expected_issues:
            if not isinstance(issue, Mapping):
                continue
            rule_ids = issue.get("rule_ids_any_of")
            if isinstance(rule_ids, list):
                values.extend(value for value in rule_ids if isinstance(value, str) and value)
    return unique_preserve_order(values)


def write_paired_differential_dump(details: Sequence[MappingLike], output_dir: Path) -> None:
    output_dir.mkdir(parents=True, exist_ok=True)
    path = output_dir / "paired-differential.jsonl"
    with path.open("w", encoding="utf-8") as dst:
        for item in details:
            dst.write(json.dumps(item, ensure_ascii=False, sort_keys=True) + "\n")
