def render_text(report: Mapping[str, Any]) -> str:
    summary = report["summary"]
    lines = [
        "Evaluation taxonomy coverage",
        (
            f"Cases: {summary['cases']}  positives: {summary['positive_cases']}  "
            f"clean controls: {summary['clean_control_cases']}  unclassified: {summary['unclassified_cases']}  "
            f"without task: {summary['cases_without_task_family']}"
        ),
        (
            f"Rules with evaluation coverage: {summary['rules_with_evaluation_coverage']}/{summary['rules_in_inventory']}  "
            f"implemented: {summary['implemented_rules_with_evaluation_coverage']}/{summary['implemented_rules_in_inventory']}"
        ),
        "",
        "Task family                         cases   pos  clean   rules  impl",
        "----------------------------------  -----  ----  -----  ------  ----",
    ]
    for task in report["tasks"]:
        lines.append(
            f"{task['id'][:34]:34}  {task['cases']:5d}  {task['positive_cases']:4d}  {task['clean_control_cases']:5d}  "
            f"{task['covered_rule_count']:2d}/{task['rule_inventory_count']:<3d}  "
            f"{task['covered_implemented_rule_count']:2d}/{task['implemented_rule_count']:<3d}"
        )

    gaps = report["gaps"]
    lines.extend(["", "Coverage gaps"])
    for label, values in (
        ("near-empty tasks", gaps["near_empty_tasks"]),
        ("no positive cases", gaps["tasks_without_positive_cases"]),
        ("no clean controls", gaps["tasks_without_clean_controls"]),
    ):
        lines.append(f"- {label}: {', '.join(values) if values else 'none'}")
    low = gaps["low_rule_coverage_tasks"]
    if low:
        lines.append("- low rule coverage: " + ", ".join(f"{item['task']}={item['covered']}/{item['rules']}" for item in low))
    else:
        lines.append("- low rule coverage: none")
    unassigned = gaps["cases_without_task_family"]
    lines.append(
        "- cases without task family: "
        + (", ".join(item["id"] for item in unassigned[:5]) if unassigned else "none")
        + (f"; +{len(unassigned) - 5} more" if len(unassigned) > 5 else "")
    )
    unmapped_covered = gaps["covered_rules_without_task_family"]
    lines.append(
        "- covered rules without task family: "
        + (", ".join(unmapped_covered) if unmapped_covered else "none")
    )

    unknown = report["unknown_labels"]
    if unknown:
        preview = ", ".join(f"{item['label']} ({item['cases']})" for item in unknown[:10])
        suffix = f"; +{len(unknown) - 10} more" if len(unknown) > 10 else ""
        lines.append(f"Unknown labels: {len(unknown)} distinct: {preview}{suffix}")
    else:
        lines.append("Unknown labels: none")

    tiny = report["tiny_slices"]
    lines.append(f"Suspiciously tiny slices: {len(tiny)}")
    for item in tiny[:8]:
        detail = item.get("polarity") or item.get("dataset") or ""
        lines.append(f"- {item['task']} / {detail}: {item['cases']}")
    if len(tiny) > 8:
        lines.append(f"- ... +{len(tiny) - 8} more in JSON")

    imbalance = report["distribution_imbalance"]
    if imbalance.get("semantic_nonempty_tasks"):
        lines.append(
            "Distribution imbalance: "
            f"semantic max/min={imbalance.get('max_to_min_ratio')} "
            f"max/median={imbalance.get('max_to_median_ratio')} "
            f"flagged={'yes' if imbalance.get('imbalanced') else 'no'}"
        )
    return "\n".join(lines) + "\n"


def parse_args(argv: Sequence[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", action="append", default=[], type=Path, help="JSONL eval fixture; repeatable")
    parser.add_argument("--input-dir", action="append", default=[], type=Path, help="Recursively scan for *.jsonl; repeatable")
    parser.add_argument("--taxonomy", type=Path, default=Path("data/evaluation-task-taxonomy.json"))
    parser.add_argument("--rules", type=Path, default=Path("rules"))
    parser.add_argument("--json-output", type=Path, help="Write the complete machine-readable report here")
    parser.add_argument("--format", choices=("text", "json"), default="text", help="stdout format (default: text)")
    return parser.parse_args(argv)


def main(argv: Sequence[str] | None = None) -> int:
    args = parse_args(argv)
    input_dirs = args.input_dir or ([] if args.input else [Path("testdata/fixtures/eval")])
    inputs = discover_inputs(args.input, input_dirs)
    if not inputs:
        raise SystemExit("no JSONL eval inputs found")
    taxonomy = load_taxonomy(args.taxonomy)
    inventory = load_rule_inventory(args.rules)
    records = load_records(inputs)
    report = build_report(records, inputs, taxonomy, inventory)
    if args.json_output:
        args.json_output.parent.mkdir(parents=True, exist_ok=True)
        args.json_output.write_text(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if args.format == "json":
        json.dump(report, sys.stdout, ensure_ascii=False, indent=2, sort_keys=True)
        sys.stdout.write("\n")
    else:
        sys.stdout.write(render_text(report))
    return 0
