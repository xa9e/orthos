def human_metric(value: Any) -> Any:
    return "N/A" if value is None else value


def print_human(report: dict[str, Any]) -> None:
    print("Evaluation report")
    print("  configuration:")
    config = report["configuration"]
    print(f"    input: {config['input_path']}")
    print(f"    rules: {config['rules_path']}")
    print(f"    profile: {config['profile']}")
    print(f"    checker: {config['checker_sample_command_shell']}")
    print(f"  examples: {report['examples']}")
    print(f"  mode: {report['mode']}")
    print_developer_breakdown(report["developer_breakdown"])

    print("\n  additional detail:")
    print(f"    expected dirty / clean: {report['expected_dirty_examples']}/{report['expected_clean_examples']}")
    print(f"    source / corrected-target diagnostics: {report['source_diagnostics']}/{report['target_diagnostics']}")
    record_detection = report["source_record_detection"]
    print(
        "    source record detection TP/FP/FN/TN: "
        f"{record_detection['tp']}/{record_detection['fp']}/{record_detection['fn']}/{record_detection['tn']}"
    )
    print(
        "    source record precision/recall/specificity/FPR/FNR/F1/F0.5: "
        f"{human_metric(record_detection['precision'])}/"
        f"{human_metric(record_detection['recall'])}/"
        f"{human_metric(record_detection['specificity'])}/"
        f"{human_metric(record_detection['fpr'])}/"
        f"{human_metric(record_detection['fnr'])}/"
        f"{human_metric(record_detection['f1'])}/"
        f"{human_metric(record_detection['f0_5'])}"
    )
    print(
        "    source record balanced-accuracy/accuracy/MCC: "
        f"{human_metric(record_detection['balanced_accuracy'])}/"
        f"{human_metric(record_detection['accuracy'])}/"
        f"{human_metric(record_detection['mcc'])}"
    )
    contract = report.get("partial_rule_contract")
    if contract:
        print(
            "    partial rule contract: "
            f"matched={contract['fully_matched_records']}/{contract['evaluated_records']} "
            f"required hits={contract['required_rule_hits']}/{contract['required_rule_pairs']} "
            f"forbidden violations={contract['forbidden_rule_violations']}/{contract['forbidden_rule_pairs']}"
        )
        for failure in contract["failures"][:5]:
            print(f"      {failure['id']}: {failure['obligation']} {failure['rule_id']}")
    exact = report.get("source_exact_rule_expectations")
    if exact:
        print(
            "    exact rule expectations: "
            f"hits={exact['hit_rule_occurrences']} "
            f"missing={exact['missing_rule_occurrences']} "
            f"unexpected={exact['unexpected_rule_occurrences']} "
            f"records={exact['evaluated_records']}"
        )
        print(
            "    exact rule TP/FP/FN/TN: "
            f"{exact['tp']}/{exact['fp']}/{exact['fn']}/{human_metric(exact['tn'])}"
        )
        print(
            "    exact rule precision/recall/F1/F0.5: "
            f"{human_metric(exact['precision'])}/{human_metric(exact['recall'])}/"
            f"{human_metric(exact['f1'])}/{human_metric(exact['f0_5'])}"
        )
    occurrence = report.get("source_occurrence_expectations")
    if occurrence:
        print(
            "    occurrence expectations: "
            f"TP/FN/FP={occurrence['tp']}/{occurrence['fn']}/{occurrence['fp']} "
            f"TN={human_metric(occurrence['tn'])} records={occurrence['evaluated_records']}"
        )
        print(
            "    occurrence precision/recall/F1/F0.5: "
            f"{human_metric(occurrence['precision'])}/{human_metric(occurrence['recall'])}/"
            f"{human_metric(occurrence['f1'])}/{human_metric(occurrence['f0_5'])}"
        )
        print(
            "    replacement outcomes: "
            f"correct/evaluable={occurrence['replacement_correct']}/{occurrence['replacement_evaluable']}"
        )
    audit = report.get("source_diagnostic_audit")
    if audit:
        print("    source diagnostic audit:")
        for verdict, count in audit["diagnostics_by_verdict"].items():
            print(f"      {verdict}: {count}")
        print(f"      missing expectations: {len(audit['missing_expectations'])}")
    gate = report.get("gate")
    if gate and gate["enabled"]:
        print(f"    release gate: {'passed' if gate['passed'] else 'failed'}")
        for failure in gate.get("failures", []):
            print(f"      failure: {failure}")
    print("    runtime:")
    for key, value in report["runtime"].items():
        print(f"      {key}: {value}")
    print("    top source rule ids:")
    for rule_id, count in report["top_source_rule_ids"]:
        print(f"      {rule_id}: {count}")
    print("    top corrected-target rule ids:")
    for rule_id, count in report["top_target_rule_ids"]:
        print(f"      {rule_id}: {count}")
    if report["unexpected_target_diagnostic_examples"]:
        print("    unexpected corrected-target diagnostic examples:")
        for example in report["unexpected_target_diagnostic_examples"][:5]:
            print(f"      {example['id']}: {', '.join(example['rule_ids'])}")


def main() -> int:
    args = parse_args()
    try:
        apply_gate_config(args)
    except ValueError as error:
        print(f"Benchmark gate configuration error: {error}", file=sys.stderr)
        return 1
    started = time.perf_counter()
    runtime = RuntimeStats()
    records = list(read_jsonl(args.input))
    args.audit_expectations_map = load_audit_expectations(args.audit_expectations)
    if args.limit is not None:
        records = records[: args.limit]
    targets = [primary_target(record) for record in records]

    runner = {
        "per-record": per_record_results,
        "batch": batch_results,
        "isolated-batch": isolated_batch_results,
    }[args.mode]
    sources = [record["input"] for record in records]
    args.reused_identical_targets = sources == targets
    args.deduplicated_documents = (
        args.mode == "isolated-batch"
        and args.isolated_protocol == "jsonl"
        and not args.no_deduplicate_documents
    )
    if args.deduplicated_documents:
        source_results, target_results = deduplicated_isolated_results(sources, targets, args, runtime)
        args.checked_documents = len(set(sources) | set(targets))
    else:
        source_results = runner(sources, args, runtime)
        target_results = source_results if args.reused_identical_targets else runner(targets, args, runtime)
        args.checked_documents = len(sources) + (0 if args.reused_identical_targets else len(targets))
    report = build_report(records, source_results, target_results, args, runtime, time.perf_counter() - started)
    occurrence_details = report.pop("_occurrence_details", {"tp": [], "fn": [], "fp": []})
    paired_details = report.pop("_paired_differential_details", [])
    occurrence_summary = report.get("source_occurrence_expectations")
    if args.diagnostic_dump_dir and occurrence_summary is not None:
        write_occurrence_dumps(
            occurrence_details,
            occurrence_summary.get("by_rule", {}),
            args.diagnostic_dump_dir,
        )
    if args.diagnostic_dump_dir and report.get("paired_differential") is not None:
        write_paired_differential_dump(paired_details, args.diagnostic_dump_dir)
    report["gate"] = benchmark_gate_report(report, args)

    print_human(report)
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if args.summary_markdown:
        args.summary_markdown.parent.mkdir(parents=True, exist_ok=True)
        args.summary_markdown.write_text(
            render_developer_breakdown_markdown(report["developer_breakdown"]),
            encoding="utf-8",
        )
    if report["gate"]["enabled"] and not report["gate"]["passed"]:
        print("Benchmark gate failed:", file=sys.stderr)
        for failure in report["gate"]["failures"]:
            print(f"  - {failure}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
