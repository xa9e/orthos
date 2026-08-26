def _ratio(numerator: int, denominator: int) -> float:
    return round(numerator / denominator, 4) if denominator else 0.0


def build_report(
    records: Sequence[Mapping[str, Any]],
    inputs: Sequence[Path],
    taxonomy: Mapping[str, Any],
    inventory: Mapping[str, RuleInfo],
) -> dict[str, Any]:
    matchers = _family_matchers(taxonomy)
    known_context = _compile(taxonomy.get("known_context_label_patterns", []))
    thresholds = taxonomy.get("thresholds", {})
    tiny_threshold = int(thresholds.get("tiny_slice_cases", 3))
    near_empty_threshold = int(thresholds.get("near_empty_task_cases", 3))
    low_rule_ratio = float(thresholds.get("low_rule_coverage_ratio", 0.2))
    imbalance_ratio = float(thresholds.get("imbalance_ratio", 4.0))

    polarities: Counter[str] = Counter()
    datasets: Counter[str] = Counter()
    labels: Counter[str] = Counter()
    unknown_labels: Counter[str] = Counter()
    task_cases: dict[str, set[str]] = defaultdict(set)
    task_polarity: dict[str, Counter[str]] = defaultdict(Counter)
    task_datasets: dict[str, Counter[str]] = defaultdict(Counter)
    rule_positive_cases: dict[str, set[str]] = defaultdict(set)
    rule_control_cases: dict[str, set[str]] = defaultdict(set)
    unassigned_cases: list[dict[str, Any]] = []

    for index, record in enumerate(records):
        case_id = str(record.get("id") or f"{record.get('__coverage_source_file')}:{record.get('__coverage_line', index + 1)}")
        polarity = case_polarity(record)
        polarities[polarity] += 1
        dataset = str(record.get("dataset") or "__unlabeled_dataset__")
        datasets[dataset] += 1
        positive_refs, control_refs = rule_references(record)
        for rule_id in positive_refs:
            rule_positive_cases[rule_id].add(case_id)
        for rule_id in control_refs:
            rule_control_cases[rule_id].add(case_id)

        assigned = case_families(record, polarity, matchers)
        if not assigned:
            unassigned_cases.append(
                {
                    "id": case_id,
                    "dataset": dataset,
                    "labels": _labels(record),
                    "source_file": str(record.get("__coverage_source_file", "")),
                    "line": int(record.get("__coverage_line", 0)),
                }
            )
        for family_id in assigned:
            task_cases[family_id].add(case_id)
            task_polarity[family_id][polarity] += 1
            task_datasets[family_id][dataset] += 1

        for label in _labels(record):
            labels[label] += 1
            known = _matches(label, known_context) or any(_matches(label, matcher["label"]) for matcher in matchers.values())
            if not known:
                unknown_labels[label] += 1

    covered_rule_ids = set(rule_positive_cases) | set(rule_control_cases)
    known_covered = covered_rule_ids & set(inventory)
    implemented = {rule_id for rule_id, rule in inventory.items() if rule.status == "implemented"}
    covered_rules_without_task_family = sorted(
        rule_id
        for rule_id in known_covered
        if not any(rule_matches_family(rule_id, matcher) for matcher in matchers.values())
    )
    task_rows: list[dict[str, Any]] = []
    near_empty_tasks: list[str] = []
    no_positive_tasks: list[str] = []
    no_control_tasks: list[str] = []
    low_rule_coverage_tasks: list[dict[str, Any]] = []
    tiny_slices: list[dict[str, Any]] = []

    for family in taxonomy["families"]:
        family_id = family["id"]
        matched_rules = sorted(rule_id for rule_id in inventory if rule_matches_family(rule_id, matchers[family_id]))
        matched_covered = sorted(set(matched_rules) & known_covered)
        matched_implemented = sorted(set(matched_rules) & implemented)
        matched_implemented_covered = sorted(set(matched_implemented) & known_covered)
        cases = len(task_cases[family_id])
        row = {
            "id": family_id,
            "title": family.get("title", family_id),
            "kind": family.get("kind", "semantic"),
            "cases": cases,
            "positive_cases": task_polarity[family_id]["positive"],
            "clean_control_cases": task_polarity[family_id]["clean_control"],
            "unclassified_cases": task_polarity[family_id]["unclassified"],
            "datasets": dict(sorted(task_datasets[family_id].items())),
            "rule_inventory_count": len(matched_rules),
            "covered_rule_count": len(matched_covered),
            "rule_coverage_ratio": _ratio(len(matched_covered), len(matched_rules)),
            "implemented_rule_count": len(matched_implemented),
            "covered_implemented_rule_count": len(matched_implemented_covered),
            "implemented_rule_coverage_ratio": _ratio(len(matched_implemented_covered), len(matched_implemented)),
            "covered_rules": matched_covered,
            "uncovered_rules": sorted(set(matched_rules) - known_covered),
        }
        task_rows.append(row)
        if cases < near_empty_threshold:
            near_empty_tasks.append(family_id)
        if family.get("kind", "semantic") == "semantic" and cases > 0:
            if row["positive_cases"] == 0:
                no_positive_tasks.append(family_id)
            if row["clean_control_cases"] == 0:
                no_control_tasks.append(family_id)
        if matched_rules and row["rule_coverage_ratio"] < low_rule_ratio:
            low_rule_coverage_tasks.append(
                {"task": family_id, "covered": len(matched_covered), "rules": len(matched_rules), "ratio": row["rule_coverage_ratio"]}
            )
        for polarity in ("positive", "clean_control"):
            count = task_polarity[family_id][polarity]
            if 0 < count < tiny_threshold:
                tiny_slices.append({"slice": "task_polarity", "task": family_id, "polarity": polarity, "cases": count})
        if family.get("kind", "semantic") == "semantic":
            for dataset, count in sorted(task_datasets[family_id].items()):
                if 0 < count < tiny_threshold:
                    tiny_slices.append({"slice": "task_dataset", "task": family_id, "dataset": dataset, "cases": count})

    semantic_counts = [row["cases"] for row in task_rows if row["kind"] == "semantic" and row["cases"] > 0]
    distribution: dict[str, Any] = {"semantic_nonempty_tasks": len(semantic_counts), "imbalanced": False}
    if semantic_counts:
        smallest = min(semantic_counts)
        largest = max(semantic_counts)
        median = float(statistics.median(semantic_counts))
        distribution.update(
            {
                "min_cases": smallest,
                "max_cases": largest,
                "median_cases": median,
                "max_to_min_ratio": round(largest / smallest, 3) if smallest else None,
                "max_to_median_ratio": round(largest / median, 3) if median else None,
                "imbalanced": bool(smallest and largest / smallest >= imbalance_ratio),
            }
        )

    polarity_imbalances: list[dict[str, Any]] = []
    for row in task_rows:
        positive = row["positive_cases"]
        control = row["clean_control_cases"]
        if positive and control:
            ratio = max(positive, control) / min(positive, control)
            if ratio >= imbalance_ratio:
                polarity_imbalances.append(
                    {"task": row["id"], "positive": positive, "clean_control": control, "ratio": round(ratio, 3)}
                )
    distribution["polarity_imbalances"] = polarity_imbalances

    rule_rows = []
    for rule_id in sorted(known_covered):
        rule = inventory[rule_id]
        mapped_tasks = sorted(
            family_id for family_id, matcher in matchers.items() if rule_matches_family(rule_id, matcher)
        )
        rule_rows.append(
            {
                "rule_id": rule_id,
                "status": rule.status,
                "domain": rule.domain,
                "task_families": mapped_tasks,
                "positive_cases": len(rule_positive_cases[rule_id]),
                "control_cases": len(rule_control_cases[rule_id]),
            }
        )

    return {
        "schema_version": 1,
        "taxonomy_version": taxonomy.get("taxonomy_version"),
        "inputs": [str(path) for path in inputs],
        "summary": {
            "cases": len(records),
            "positive_cases": polarities["positive"],
            "clean_control_cases": polarities["clean_control"],
            "unclassified_cases": polarities["unclassified"],
            "cases_without_task_family": len(unassigned_cases),
            "datasets": dict(sorted(datasets.items())),
            "distinct_labels": len(labels),
            "rules_in_inventory": len(inventory),
            "implemented_rules_in_inventory": len(implemented),
            "rules_with_evaluation_coverage": len(known_covered),
            "implemented_rules_with_evaluation_coverage": len(known_covered & implemented),
        },
        "tasks": task_rows,
        "rule_coverage": {
            "covered_rules": rule_rows,
            "uncovered_rules": sorted(set(inventory) - known_covered),
            "uncovered_implemented_rules": sorted(implemented - known_covered),
        },
        "gaps": {
            "near_empty_tasks": near_empty_tasks,
            "tasks_without_positive_cases": no_positive_tasks,
            "tasks_without_clean_controls": no_control_tasks,
            "low_rule_coverage_tasks": low_rule_coverage_tasks,
            "cases_without_task_family": unassigned_cases,
            "covered_rules_without_task_family": covered_rules_without_task_family,
        },
        "unknown_labels": [
            {"label": label, "cases": count} for label, count in sorted(unknown_labels.items(), key=lambda item: (-item[1], item[0].casefold()))
        ],
        "tiny_slices": tiny_slices,
        "distribution_imbalance": distribution,
        "notes": {
            "rule_coverage_basis": "Explicit benchmark expectations only; observed checker diagnostics are intentionally ignored.",
            "task_mapping": "A case or rule may belong to multiple high-level families; the taxonomy is not a 1:1 rule classification.",
        },
    }
