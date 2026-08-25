def expected_issues_for_record(record: MappingLike) -> tuple[dict[str, Any], ...] | None:
    """Read occurrence expectations. Offsets are UTF-8 bytes, matching Orthos Span."""
    metadata = record.get("metadata")
    if not isinstance(metadata, Mapping) or "expected_issues" not in metadata:
        return None
    raw = metadata["expected_issues"]
    record_id = clean_text(record.get("id"))
    if not isinstance(raw, list):
        raise ValueError(f"record {record_id!r}: metadata.expected_issues must be a list")
    out: list[dict[str, Any]] = []
    for index, item in enumerate(raw):
        if not isinstance(item, Mapping):
            raise ValueError(
                f"record {record_id!r}: metadata.expected_issues[{index}] must be an object"
            )
        start = item.get("start")
        end = item.get("end")
        if not isinstance(start, int) or isinstance(start, bool) or start < 0:
            raise ValueError(
                f"record {record_id!r}: expected_issues[{index}].start must be a non-negative integer"
            )
        if not isinstance(end, int) or isinstance(end, bool) or end < start:
            raise ValueError(
                f"record {record_id!r}: expected_issues[{index}].end must be an integer >= start"
            )
        rule_ids = item.get("rule_ids_any_of", [])
        replacements = item.get("replacement_any_of", [])
        if not isinstance(rule_ids, list) or any(not isinstance(value, str) for value in rule_ids):
            raise ValueError(
                f"record {record_id!r}: expected_issues[{index}].rule_ids_any_of must be a list of strings"
            )
        if not isinstance(replacements, list) or any(
            not isinstance(value, str) for value in replacements
        ):
            raise ValueError(
                f"record {record_id!r}: expected_issues[{index}].replacement_any_of must be a list of strings"
            )
        tolerance = item.get("span_tolerance", 0)
        if not isinstance(tolerance, int) or isinstance(tolerance, bool) or tolerance < 0:
            raise ValueError(
                f"record {record_id!r}: expected_issues[{index}].span_tolerance must be a non-negative integer"
            )
        normalized = dict(item)
        normalized["start"] = start
        normalized["end"] = end
        normalized["rule_ids_any_of"] = unique_preserve_order(rule_ids)
        normalized["replacement_any_of"] = unique_preserve_order(replacements)
        normalized["span_tolerance"] = tolerance
        out.append(normalized)
    return tuple(out)


def _gold_issue_key(gold: MappingLike) -> str:
    rule_ids = [clean_text(value) for value in gold.get("rule_ids_any_of", []) if clean_text(value)]
    if len(rule_ids) == 1:
        return rule_ids[0]
    if rule_ids:
        return "any_of:" + "|".join(sorted(rule_ids))
    for key in ("external_label", "label", "generator", "phenomenon"):
        value = clean_text(gold.get(key))
        if value:
            return "external:" + value
    return "<span-only>"


def occurrence_expectation_evaluation(
    records: Sequence[MappingLike], results: Sequence[CheckResult]
) -> tuple[dict[str, Any] | None, dict[str, list[dict[str, Any]]]]:
    evaluated = clean_controls = 0
    tp = fn = fp = fully_matched_records = 0
    location_tp = location_fn = location_fp = 0
    rule_evaluable = rule_correct = 0
    replacement_evaluable = replacement_correct = 0
    details: dict[str, list[dict[str, Any]]] = {"tp": [], "fn": [], "fp": []}
    by_rule: dict[str, Counter[str]] = defaultdict(Counter)

    for record, result in zip(records, results):
        expected = expected_issues_for_record(record)
        if expected is None:
            continue
        evaluated += 1
        clean_controls += int(not expected)
        diagnostics = list(result.issues)
        matches, missing, unexpected = _match_expected_issues(
            expected, diagnostics, record, require_rule=True
        )
        location_matches, location_missing, location_unexpected = _match_expected_issues(
            expected, diagnostics, record, require_rule=False
        )
        location_tp += len(location_matches)
        location_fn += len(location_missing)
        location_fp += len(location_unexpected)
        for gold_index, diagnostic_index in location_matches:
            gold = expected[gold_index]
            if gold.get("rule_ids_any_of"):
                rule_evaluable += 1
                rule_correct += int(rule_compatible(gold, diagnostics[diagnostic_index]))

        fully_matched_records += int(not missing and not unexpected)
        tp += len(matches)
        fn += len(missing)
        fp += len(unexpected)
        base = {
            "id": clean_text(record.get("id")),
            "dataset": clean_text(record.get("dataset")),
            "input": str(record.get("input", "")),
        }
        for gold_index, diagnostic_index in matches:
            gold = dict(expected[gold_index])
            diagnostic = dict(diagnostics[diagnostic_index])
            key = _gold_issue_key(gold)
            replacement_state = diagnostic_replacement_correct(gold, diagnostic, record)
            by_rule[key]["tp"] += 1
            if replacement_state is not None:
                replacement_evaluable += 1
                replacement_correct += int(replacement_state)
                by_rule[key]["replacement_evaluable"] += 1
                by_rule[key]["replacement_correct"] += int(replacement_state)
            details["tp"].append(
                {
                    **base,
                    "gold_issue": gold,
                    "diagnostic": diagnostic,
                    "replacement_correct": replacement_state,
                }
            )
        for gold_index in missing:
            gold = dict(expected[gold_index])
            key = _gold_issue_key(gold)
            by_rule[key]["fn"] += 1
            details["fn"].append({**base, "gold_issue": gold})
        for diagnostic_index in unexpected:
            diagnostic = dict(diagnostics[diagnostic_index])
            key = clean_text(diagnostic.get("rule_id")) or "<unknown-rule>"
            by_rule[key]["fp"] += 1
            details["fp"].append({**base, "diagnostic": diagnostic})

    if not evaluated:
        return None, details

    precision = rate(tp, tp + fp) if tp + fp else None
    recall = rate(tp, tp + fn) if tp + fn else None
    location_precision = rate(location_tp, location_tp + location_fp) if location_tp + location_fp else None
    location_recall = rate(location_tp, location_tp + location_fn) if location_tp + location_fn else None
    by_rule_report = _occurrence_by_rule_report(by_rule)
    summary = {
        "evaluated_records": evaluated,
        "clean_control_records": clean_controls,
        "gold_issues": tp + fn,
        "tp": tp,
        "fn": fn,
        "fp": fp,
        "precision": rounded_or_none(precision),
        "recall": rounded_or_none(recall),
        "f0_5": rounded_or_none(fbeta(precision, recall, beta=0.5)),
        "location_tp": location_tp,
        "location_fn": location_fn,
        "location_fp": location_fp,
        "location_precision": rounded_or_none(location_precision),
        "location_recall": rounded_or_none(location_recall),
        "rule_evaluable_location_matches": rule_evaluable,
        "rule_correct": rule_correct,
        "rule_incorrect": rule_evaluable - rule_correct,
        "rule_accuracy": rounded_or_none(rate(rule_correct, rule_evaluable)) if rule_evaluable else None,
        "replacement_evaluable": replacement_evaluable,
        "replacement_correct": replacement_correct,
        "replacement_incorrect": replacement_evaluable - replacement_correct,
        "replacement_accuracy": rounded_or_none(rate(replacement_correct, replacement_evaluable))
        if replacement_evaluable
        else None,
        "fully_matched_records": fully_matched_records,
        "by_rule": by_rule_report,
        "fn_examples": details["fn"][:20],
        "fp_examples": details["fp"][:20],
    }
    return summary, details


def _occurrence_by_rule_report(
    by_rule: Mapping[str, Counter[str]],
) -> dict[str, dict[str, Any]]:
    out: dict[str, dict[str, Any]] = {}
    for key, counts in sorted(by_rule.items()):
        tp = counts["tp"]
        fp = counts["fp"]
        fn = counts["fn"]
        precision = rate(tp, tp + fp) if tp + fp else None
        recall = rate(tp, tp + fn) if tp + fn else None
        replacement_evaluable = counts["replacement_evaluable"]
        replacement_correct = counts["replacement_correct"]
        out[key] = {
            "tp": tp,
            "fp": fp,
            "fn": fn,
            "precision": rounded_or_none(precision),
            "recall": rounded_or_none(recall),
            "f0_5": rounded_or_none(fbeta(precision, recall, beta=0.5)),
            "replacement_evaluable": replacement_evaluable,
            "replacement_correct": replacement_correct,
            "replacement_accuracy": rounded_or_none(
                rate(replacement_correct, replacement_evaluable)
            )
            if replacement_evaluable
            else None,
        }
    return out
