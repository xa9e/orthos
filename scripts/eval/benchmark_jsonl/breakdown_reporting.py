BREAKDOWN_RANKING_MIN_SUPPORT = 3
BREAKDOWN_RANKING_LIMIT = 8
BREAKDOWN_TERMINAL_MAX_ROWS = 40
UNKNOWN_SLICE = "__unknown__"


def _rate_metric(numerator: int, denominator: int) -> dict[str, Any]:
    value = rate(numerator, denominator) if denominator else None
    return {
        "value": rounded_or_none(value),
        "numerator": numerator,
        "denominator": denominator,
        "support": denominator,
    }


def _f_metric(precision: MappingLike, recall: MappingLike) -> dict[str, Any]:
    value = fbeta(precision.get("value"), recall.get("value"), beta=0.5)
    return {
        "value": rounded_or_none(value),
        "support": {
            "precision": int(precision.get("denominator", 0)),
            "recall": int(recall.get("denominator", 0)),
        },
    }


def _null_f_metric() -> dict[str, Any]:
    return {"value": None, "support": {"precision": 0, "recall": 0}}


def _metadata_values(record: MappingLike, key: str) -> list[str]:
    metadata = record.get("metadata")
    if not isinstance(metadata, Mapping):
        return []
    raw = metadata.get(key)
    if isinstance(raw, str):
        value = clean_text(raw)
        return [value] if value else []
    if isinstance(raw, Sequence) and not isinstance(raw, (str, bytes)):
        values = [clean_text(value) for value in raw if isinstance(value, str)]
        return sorted({value for value in values if value})
    return []


def _dimension_values(record: MappingLike, dimension: str) -> list[str]:
    if dimension == "dataset":
        return [clean_text(record.get("dataset")) or UNKNOWN_SLICE]
    if dimension == "domain":
        explicit = _metadata_values(record, "domain")
        if explicit:
            return explicit
        inferred = sorted(label_domains(record.get("labels", [])))
        return inferred or [UNKNOWN_SLICE]
    if dimension == "task_label":
        values = [f"task:{value}" for value in _metadata_values(record, "task")]
        labels = [clean_text(label) for label in record.get("labels", []) if clean_text(label)]
        values.extend(f"label:{value}" for value in labels)
        return sorted(set(values)) or ["label:__unlabeled__"]
    if dimension == "cleanliness":
        target = primary_target(record)
        return ["dirty" if expected_dirty(record, target) else "clean"]
    raise ValueError(f"unsupported breakdown dimension: {dimension}")


def _slice_occurrence_metrics(
    records: Sequence[MappingLike], results: Sequence[CheckResult]
) -> tuple[dict[str, Any], dict[str, Any]]:
    summary, _ = occurrence_expectation_evaluation(records, results)
    if summary is None:
        precision = _rate_metric(0, 0)
        recall = _rate_metric(0, 0)
        return (
            {
                "precision": precision,
                "recall": recall,
                "f0_5": _f_metric(precision, recall),
                "false_positive_rate": _rate_metric(0, 0),
                "miss_rate": _rate_metric(0, 0),
                "tp": 0,
                "fp": 0,
                "fn": 0,
                "evaluated_records": 0,
            },
            {
                "replacement_accuracy": _rate_metric(0, 0),
                "evaluable": 0,
                "correct": 0,
            },
        )

    tp = int(summary["tp"])
    fp = int(summary["fp"])
    fn = int(summary["fn"])
    precision = _rate_metric(tp, tp + fp)
    recall = _rate_metric(tp, tp + fn)
    replacement_evaluable = int(summary["replacement_evaluable"])
    replacement_correct = int(summary["replacement_correct"])
    return (
        {
            "precision": precision,
            "recall": recall,
            "f0_5": _f_metric(precision, recall),
            "false_positive_rate": _rate_metric(fp, tp + fp),
            "miss_rate": _rate_metric(fn, tp + fn),
            "tp": tp,
            "fp": fp,
            "fn": fn,
            "evaluated_records": int(summary["evaluated_records"]),
        },
        {
            "replacement_accuracy": _rate_metric(replacement_correct, replacement_evaluable),
            "evaluable": replacement_evaluable,
            "correct": replacement_correct,
        },
    )


def _build_slice_metrics(
    records: Sequence[MappingLike],
    source_results: Sequence[CheckResult],
    target_results: Sequence[CheckResult],
) -> dict[str, Any]:
    targets = [primary_target(record) for record in records]
    dirty_flags = [expected_dirty(record, target) for record, target in zip(records, targets)]
    dirty_records = sum(dirty_flags)
    clean_records = len(records) - dirty_records
    dirty_detected = sum(
        int(dirty and result.issue_count > 0) for dirty, result in zip(dirty_flags, source_results)
    )
    clean_detected = sum(
        int((not dirty) and result.issue_count > 0)
        for dirty, result in zip(dirty_flags, source_results)
    )
    target_fp_records = sum(int(result.issue_count > 0) for result in target_results)
    source_diagnostics = sum(result.issue_count for result in source_results)
    target_diagnostics = sum(result.issue_count for result in target_results)

    precision_proxy = _rate_metric(dirty_detected, dirty_detected + target_fp_records)
    recall_proxy = _rate_metric(dirty_detected, dirty_records)
    occurrence, correction = _slice_occurrence_metrics(records, source_results)
    return {
        "sample_count": len(records),
        "dirty_records": dirty_records,
        "clean_records": clean_records,
        "source_diagnostics": source_diagnostics,
        "target_diagnostics": target_diagnostics,
        "detection": {
            "precision_proxy": precision_proxy,
            "recall_proxy": recall_proxy,
            "f0_5_proxy": _f_metric(precision_proxy, recall_proxy),
            "dirty_miss_rate": _rate_metric(dirty_records - dirty_detected, dirty_records),
            "clean_source_trigger_rate": _rate_metric(clean_detected, clean_records),
            "corrected_target_false_positive_rate": _rate_metric(target_fp_records, len(records)),
            "occurrence": occurrence,
        },
        "correction": correction,
    }


def _grouped_slice_metrics(
    records: Sequence[MappingLike],
    source_results: Sequence[CheckResult],
    target_results: Sequence[CheckResult],
    dimension: str,
) -> list[dict[str, Any]]:
    groups: dict[str, list[int]] = defaultdict(list)
    for index, record in enumerate(records):
        for value in _dimension_values(record, dimension):
            groups[value].append(index)

    rows: list[dict[str, Any]] = []
    values = sorted(groups)
    if dimension == "cleanliness":
        values = [value for value in ("dirty", "clean") if value in groups]
    for value in values:
        indices = groups[value]
        metrics = _build_slice_metrics(
            [records[index] for index in indices],
            [source_results[index] for index in indices],
            [target_results[index] for index in indices],
        )
        rows.append({"value": value, **metrics})
    return rows


def _rule_record_support(
    records: Sequence[MappingLike],
    source_results: Sequence[CheckResult],
    target_results: Sequence[CheckResult],
) -> dict[str, int]:
    support: dict[str, set[int]] = defaultdict(set)
    for index, (record, source_result, target_result) in enumerate(
        zip(records, source_results, target_results)
    ):
        rules = set(source_result.rule_ids) | set(target_result.rule_ids)
        exact = exact_expected_rule_ids(record)
        if exact is not None:
            rules.update(exact)
        expected = expected_issues_for_record(record)
        if expected is not None:
            for issue in expected:
                rules.update(clean_text(rule) for rule in issue.get("rule_ids_any_of", []) if clean_text(rule))
                gold_key = _gold_issue_key(issue)
                if gold_key:
                    support[gold_key].add(index)
        for rule in rules:
            if rule:
                support[rule].add(index)
    return {rule: len(indices) for rule, indices in support.items()}


def _rule_rows(
    records: Sequence[MappingLike],
    source_results: Sequence[CheckResult],
    target_results: Sequence[CheckResult],
    occurrence_summary: MappingLike | None,
    exact_summary: MappingLike | None,
) -> list[dict[str, Any]]:
    source_counts = Counter(rule for result in source_results for rule in result.rule_ids)
    target_counts = Counter(rule for result in target_results for rule in result.rule_ids)
    occurrence_by_rule = dict(occurrence_summary.get("by_rule", {})) if occurrence_summary else {}
    exact_by_rule = dict(exact_summary.get("by_rule", {})) if exact_summary else {}
    sample_support = _rule_record_support(records, source_results, target_results)
    keys = sorted(set(source_counts) | set(target_counts) | set(occurrence_by_rule) | set(exact_by_rule))
    rows: list[dict[str, Any]] = []
    for rule in keys:
        occurrence = occurrence_by_rule.get(rule)
        exact = exact_by_rule.get(rule)
        if occurrence is not None:
            tp = int(occurrence.get("tp", 0))
            fp = int(occurrence.get("fp", 0))
            fn = int(occurrence.get("fn", 0))
            precision = _rate_metric(tp, tp + fp)
            recall = _rate_metric(tp, tp + fn)
            replacement_evaluable = int(occurrence.get("replacement_evaluable", 0))
            replacement_correct = int(occurrence.get("replacement_correct", 0))
            basis = "occurrence_expectations"
            correction = {
                "replacement_accuracy": _rate_metric(replacement_correct, replacement_evaluable),
                "evaluable": replacement_evaluable,
                "correct": replacement_correct,
            }
        elif exact is not None:
            tp = int(exact.get("hit_rule_occurrences", 0))
            fp = int(exact.get("unexpected_rule_occurrences", 0))
            fn = int(exact.get("missing_rule_occurrences", 0))
            precision = _rate_metric(tp, tp + fp)
            recall = _rate_metric(tp, tp + fn)
            basis = "exact_rule_expectations"
            correction = {
                "replacement_accuracy": _rate_metric(0, 0),
                "evaluable": 0,
                "correct": 0,
            }
        else:
            tp = fp = fn = 0
            precision = _rate_metric(0, 0)
            recall = _rate_metric(0, 0)
            basis = "diagnostics_only"
            correction = {
                "replacement_accuracy": _rate_metric(0, 0),
                "evaluable": 0,
                "correct": 0,
            }
        rows.append(
            {
                "value": rule,
                "sample_count": int(sample_support.get(rule, 0)),
                "source_diagnostics": int(source_counts[rule]),
                "target_diagnostics": int(target_counts[rule]),
                "basis": basis,
                "detection": {
                    "precision": precision,
                    "recall": recall,
                    "f0_5": _f_metric(precision, recall),
                    "false_positive_rate": _rate_metric(fp, tp + fp),
                    "miss_rate": _rate_metric(fn, tp + fn),
                    "tp": tp,
                    "fp": fp,
                    "fn": fn,
                },
                "correction": correction,
            }
        )
    return rows


def _metric_min_support(metric: MappingLike) -> int:
    support = metric.get("support", 0)
    if isinstance(support, Mapping):
        values = [int(value) for value in support.values()]
        return min(values) if values else 0
    return int(support)


def _ranking_entry(
    dimension: str, row: MappingLike, metric_name: str, metric: MappingLike
) -> dict[str, Any]:
    return {
        "dimension": dimension,
        "value": row["value"],
        "sample_count": int(row.get("sample_count", 0)),
        "metric": metric_name,
        "rate": dict(metric),
    }


def _eligible_ranking_metric(row: MappingLike, metric: MappingLike) -> bool:
    return (
        metric.get("value") is not None
        and int(row.get("sample_count", 0)) >= BREAKDOWN_RANKING_MIN_SUPPORT
        and _metric_min_support(metric) >= BREAKDOWN_RANKING_MIN_SUPPORT
    )


def _rank_breakdown_slices(dimensions: MappingLike) -> dict[str, Any]:
    quality: list[dict[str, Any]] = []
    high_fp: list[dict[str, Any]] = []
    high_fn: list[dict[str, Any]] = []

    for dimension in ("dataset", "domain", "task_label"):
        for row in dimensions.get(dimension, []):
            quality_metric = row["detection"]["f0_5_proxy"]
            fp_metric = row["detection"]["corrected_target_false_positive_rate"]
            fn_metric = row["detection"]["dirty_miss_rate"]
            if _eligible_ranking_metric(row, quality_metric):
                quality.append(_ranking_entry(dimension, row, "f0_5_proxy", quality_metric))
            if _eligible_ranking_metric(row, fp_metric) and fp_metric["numerator"] > 0:
                high_fp.append(
                    _ranking_entry(dimension, row, "corrected_target_false_positive_rate", fp_metric)
                )
            if _eligible_ranking_metric(row, fn_metric) and fn_metric["numerator"] > 0:
                high_fn.append(_ranking_entry(dimension, row, "dirty_miss_rate", fn_metric))

    for row in dimensions.get("rule", []):
        quality_metric = row["detection"]["f0_5"]
        fp_metric = row["detection"]["false_positive_rate"]
        fn_metric = row["detection"]["miss_rate"]
        if _eligible_ranking_metric(row, quality_metric):
            quality.append(_ranking_entry("rule", row, "f0_5", quality_metric))
        if _eligible_ranking_metric(row, fp_metric) and fp_metric["numerator"] > 0:
            high_fp.append(_ranking_entry("rule", row, "false_positive_rate", fp_metric))
        if _eligible_ranking_metric(row, fn_metric) and fn_metric["numerator"] > 0:
            high_fn.append(_ranking_entry("rule", row, "miss_rate", fn_metric))

    def tie_key(item: MappingLike) -> tuple[Any, ...]:
        return (
            -_metric_min_support(item["rate"]),
            str(item["dimension"]),
            str(item["value"]),
        )

    weak = sorted(
        quality,
        key=lambda item: (float(item["rate"]["value"]), *tie_key(item)),
    )[:BREAKDOWN_RANKING_LIMIT]
    strong = sorted(
        quality,
        key=lambda item: (-float(item["rate"]["value"]), *tie_key(item)),
    )[:BREAKDOWN_RANKING_LIMIT]
    high_fp = sorted(
        high_fp,
        key=lambda item: (-float(item["rate"]["value"]), *tie_key(item)),
    )[:BREAKDOWN_RANKING_LIMIT]
    high_fn = sorted(
        high_fn,
        key=lambda item: (-float(item["rate"]["value"]), *tie_key(item)),
    )[:BREAKDOWN_RANKING_LIMIT]
    return {
        "ranking_min_support": BREAKDOWN_RANKING_MIN_SUPPORT,
        "weak": weak,
        "strong": strong,
        "high_false_positive": high_fp,
        "high_false_negative": high_fn,
    }


def build_developer_breakdown(
    records: Sequence[MappingLike],
    source_results: Sequence[CheckResult],
    target_results: Sequence[CheckResult],
    occurrence_summary: MappingLike | None,
    exact_summary: MappingLike | None,
) -> dict[str, Any]:
    dimensions = {
        dimension: _grouped_slice_metrics(records, source_results, target_results, dimension)
        for dimension in ("dataset", "domain", "task_label", "cleanliness")
    }
    dimensions["rule"] = _rule_rows(
        records, source_results, target_results, occurrence_summary, exact_summary
    )
    return {
        "version": 1,
        "overall": _build_slice_metrics(records, source_results, target_results),
        "dimensions": dimensions,
        "rankings": _rank_breakdown_slices(dimensions),
        "notes": {
            "precision_proxy": "Detected dirty records / (detected dirty records + corrected-target records with diagnostics).",
            "recall_proxy": "Dirty records with at least one source diagnostic / dirty records.",
            "corrected_target_false_positive_rate": "Corrected-target records with any diagnostic / records in the slice.",
            "clean_source_trigger_rate": "Clean source controls with any diagnostic / clean source controls in the slice.",
            "occurrence": "Strict occurrence precision/recall comes from the existing expected_issues evaluator when available.",
            "correction": "Replacement accuracy is reported only for matched expected issues with evaluable replacement expectations.",
            "rankings": f"Top lists exclude slices with fewer than {BREAKDOWN_RANKING_MIN_SUPPORT} samples or metric-support observations; tiny slices remain in the full tables.",
            "baseline": "This is a single-run breakdown, not a baseline comparator; compare runs with the dedicated comparator.",
        },
    }


def _format_rate_metric(metric: MappingLike) -> str:
    value = metric.get("value")
    support = metric.get("support", 0)
    if isinstance(support, Mapping):
        suffix = f"P n={int(support.get('precision', 0))}, R n={int(support.get('recall', 0))}"
        return f"N/A ({suffix})" if value is None else f"{float(value) * 100:.1f}% ({suffix})"
    numerator = int(metric.get("numerator", 0))
    denominator = int(metric.get("denominator", support or 0))
    return f"N/A ({numerator}/{denominator})" if value is None else f"{float(value) * 100:.1f}% ({numerator}/{denominator})"


def _ascii_table(headers: Sequence[str], rows: Sequence[Sequence[Any]]) -> str:
    text_rows = [[str(value) for value in row] for row in rows]
    widths = [len(header) for header in headers]
    for row in text_rows:
        for index, value in enumerate(row):
            widths[index] = max(widths[index], len(value))
    header_line = " | ".join(header.ljust(widths[index]) for index, header in enumerate(headers))
    separator = "-+-".join("-" * width for width in widths)
    body = [" | ".join(value.ljust(widths[index]) for index, value in enumerate(row)) for row in text_rows]
    return "\n".join([header_line, separator, *body])


def _format_occurrence_pair(occurrence: MappingLike) -> str:
    return (
        f"P {_format_rate_metric(occurrence['precision'])}; "
        f"R {_format_rate_metric(occurrence['recall'])}"
    )


def _general_table_rows(rows: Sequence[MappingLike]) -> list[list[str]]:
    out: list[list[str]] = []
    for row in rows:
        detection = row["detection"]
        out.append(
            [
                str(row["value"]),
                str(row["sample_count"]),
                str(row["source_diagnostics"]),
                _format_rate_metric(detection["precision_proxy"]),
                _format_rate_metric(detection["recall_proxy"]),
                _format_rate_metric(detection["f0_5_proxy"]),
                _format_rate_metric(detection["corrected_target_false_positive_rate"]),
                _format_rate_metric(detection["clean_source_trigger_rate"]),
                _format_occurrence_pair(detection["occurrence"]),
                _format_rate_metric(row["correction"]["replacement_accuracy"]),
            ]
        )
    return out


def _rule_table_rows(rows: Sequence[MappingLike]) -> list[list[str]]:
    return [
        [
            str(row["value"]),
            str(row["sample_count"]),
            str(row["source_diagnostics"]),
            str(row["target_diagnostics"]),
            _format_rate_metric(row["detection"]["precision"]),
            _format_rate_metric(row["detection"]["recall"]),
            _format_rate_metric(row["detection"]["f0_5"]),
            _format_rate_metric(row["correction"]["replacement_accuracy"]),
        ]
        for row in rows
    ]


def _print_table_with_limit(headers: Sequence[str], rows: Sequence[Sequence[Any]]) -> None:
    visible = list(rows[:BREAKDOWN_TERMINAL_MAX_ROWS])
    print(_ascii_table(headers, visible))
    if len(rows) > len(visible):
        print(f"... {len(rows) - len(visible)} more rows in JSON/Markdown output")


def print_developer_breakdown(breakdown: MappingLike) -> None:
    print("  developer breakdown (single run; not a baseline comparison):")
    overall = {"value": "overall", **breakdown["overall"]}
    general_headers = (
        "slice", "n", "src diag", "P proxy", "R dirty", "F0.5", "target FP", "clean trigger", "occ P/R", "fix acc"
    )
    _print_table_with_limit(general_headers, _general_table_rows([overall]))
    for dimension, title in (
        ("dataset", "dataset"),
        ("domain", "domain"),
        ("task_label", "task / label"),
        ("cleanliness", "clean vs dirty"),
    ):
        rows = breakdown["dimensions"][dimension]
        if not rows:
            continue
        print(f"\n  {title}:")
        _print_table_with_limit(general_headers, _general_table_rows(rows))
    rule_rows = breakdown["dimensions"]["rule"]
    if rule_rows:
        print("\n  rule:")
        _print_table_with_limit(
            ("rule", "n", "src diag", "target diag", "P", "R", "F0.5", "fix acc"),
            _rule_table_rows(rule_rows),
        )
    for key, title in (
        ("weak", "top weak slices"),
        ("strong", "top strong slices"),
        ("high_false_positive", "high-FP slices"),
        ("high_false_negative", "high-FN slices"),
    ):
        items = breakdown["rankings"][key]
        print(f"\n  {title} (min support {breakdown['rankings']['ranking_min_support']}):")
        if not items:
            print("    N/A")
            continue
        rows = [
            [
                f"{item['dimension']}:{item['value']}",
                item["sample_count"],
                item["metric"],
                _format_rate_metric(item["rate"]),
            ]
            for item in items
        ]
        print(_ascii_table(("slice", "n", "metric", "rate"), rows))


def _markdown_table(headers: Sequence[str], rows: Sequence[Sequence[Any]]) -> str:
    def esc(value: Any) -> str:
        return str(value).replace("|", "\\|").replace("\n", " ")

    lines = ["| " + " | ".join(esc(header) for header in headers) + " |"]
    lines.append("| " + " | ".join("---" for _ in headers) + " |")
    lines.extend("| " + " | ".join(esc(value) for value in row) + " |" for row in rows)
    return "\n".join(lines)


def render_developer_breakdown_markdown(breakdown: MappingLike) -> str:
    general_headers = (
        "Slice", "n", "Source diagnostics", "Precision proxy", "Dirty recall", "F0.5", "Target FP", "Clean trigger", "Occurrence P / R", "Fix accuracy"
    )
    overall = {"value": "overall", **breakdown["overall"]}
    parts = [
        "# Orthos benchmark breakdown",
        "",
        "Single-run developer view. It is not a baseline comparison.",
        "",
        "## Overall",
        "",
        _markdown_table(general_headers, _general_table_rows([overall])),
    ]
    for dimension, title in (
        ("dataset", "Dataset"),
        ("domain", "Domain"),
        ("task_label", "Task / label"),
        ("cleanliness", "Clean vs dirty"),
    ):
        rows = breakdown["dimensions"][dimension]
        if rows:
            parts.extend(["", f"## {title}", "", _markdown_table(general_headers, _general_table_rows(rows))])
    rule_rows = breakdown["dimensions"]["rule"]
    if rule_rows:
        parts.extend(
            [
                "",
                "## Rule",
                "",
                _markdown_table(
                    ("Rule", "n", "Source diagnostics", "Target diagnostics", "Precision", "Recall", "F0.5", "Fix accuracy"),
                    _rule_table_rows(rule_rows),
                ),
            ]
        )
    for key, title in (
        ("weak", "Top weak slices"),
        ("strong", "Top strong slices"),
        ("high_false_positive", "High-FP slices"),
        ("high_false_negative", "High-FN slices"),
    ):
        items = breakdown["rankings"][key]
        parts.extend(["", f"## {title}", ""])
        if not items:
            parts.append("N/A")
            continue
        parts.append(
            _markdown_table(
                ("Slice", "n", "Metric", "Rate"),
                [
                    (
                        f"{item['dimension']}:{item['value']}",
                        item["sample_count"],
                        item["metric"],
                        _format_rate_metric(item["rate"]),
                    )
                    for item in items
                ],
            )
        )
    parts.extend(
        [
            "",
            "## Reading the report",
            "",
            f"- Rankings require at least {breakdown['rankings']['ranking_min_support']} samples and metric-support observations; tiny slices remain in the full tables.",
            "- `N/A` means the metric denominator is unavailable or zero; it is never rendered as a synthetic 0%.",
            "- Precision/recall occurrence metrics reuse the existing expected-issue evaluator when those annotations are available.",
            "- To answer whether a change became more practical rather than merely noisier, read dirty recall together with precision proxy, corrected-target FP, clean-trigger rate, and fix accuracy; use the separate baseline comparator for before/after deltas.",
        ]
    )
    return "\n".join(parts) + "\n"
