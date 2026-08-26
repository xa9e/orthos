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
    print(f"  expected dirty examples: {report['expected_dirty_examples']}")
    print(f"  source diagnostics: {report['source_diagnostics']}")
    print(f"  source diagnostics / 1,000 sentences: {report['source_diagnostics_per_1000_sentences']}")
    print(f"  source diagnostics / 1,000 tokens: {report['source_diagnostics_per_1000_tokens']}")
    print(f"  corrected-target diagnostics: {report['target_diagnostics']}")
    print(f"  corrected-target diagnostics / 1,000 sentences: {report['target_diagnostics_per_1000_sentences']}")
    print(f"  corrected-target diagnostics / 1,000 tokens: {report['target_diagnostics_per_1000_tokens']}")
    print(f"  false-positive target sentences: {report['false_positive_target_sentences']}")
    print(f"  false-positive target sentence rate: {report['false_positive_target_sentence_rate']}")
    print(f"  false-positive diagnostics / 1,000 target tokens: {report['false_positive_diagnostics_per_1000_target_tokens']}")
    print(f"  source detection precision proxy: {report['source_detection_precision_proxy']}")
    print(f"  source detection recall proxy: {report['source_detection_recall_proxy']}")
    print(f"  source detection F0.5 proxy: {report['source_detection_f0_5_proxy']}")
    record_detection = report["source_record_detection"]
    print("  source record detection (explicit reference labels):")
    print(
        f"    TP/FP/FN/TN: {record_detection['tp']}/{record_detection['fp']}/"
        f"{record_detection['fn']}/{record_detection['tn']}"
    )
    print(
        f"    precision/recall(sensitivity): {human_metric(record_detection['precision'])}/"
        f"{human_metric(record_detection['recall'])}"
    )
    print(
        f"    specificity/FPR/FNR: {human_metric(record_detection['specificity'])}/"
        f"{human_metric(record_detection['fpr'])}/{human_metric(record_detection['fnr'])}"
    )
    print(f"    F1/F0.5: {human_metric(record_detection['f1'])}/{human_metric(record_detection['f0_5'])}")
    print(
        "    balanced accuracy/accuracy/MCC: "
        f"{human_metric(record_detection['balanced_accuracy'])}/{human_metric(record_detection['accuracy'])}/"
        f"{human_metric(record_detection['mcc'])}"
    )
    print(f"  label-domain hit rate: {report['label_domain_hit_rate']}")
    print(f"  mappable labeled examples: {report['target_rule_mappable_examples']}")
    exact = report.get("source_exact_rule_expectations")
    if exact:
        print("  exact source rule expectations:")
        print(f"    rule precision: {exact['rule_precision']}")
        print(f"    rule recall: {exact['rule_recall']}")
        print(f"    rule F0.5: {exact['rule_f0_5']}")
        print(f"    TP/FP/FN/TN: {exact['tp']}/{exact['fp']}/{exact['fn']}/{human_metric(exact['tn'])}")
        print(f"    rule F1: {human_metric(exact['f1'])}")
        print(f"    fully matched records: {exact['fully_matched_records']}/{exact['evaluated_records']}")
        print(f"    clean-control false-positive rate: {exact['clean_control_false_positive_rate']}")
        print(f"    mismatches: {len(exact['mismatches'])}")
        if exact.get("by_domain"):
            print("    exact metrics by rule domain:")
            for domain, metrics in exact["by_domain"].items():
                print(
                    f"      {domain}: precision={metrics['rule_precision']} "
                    f"recall={metrics['rule_recall']} f0.5={metrics['rule_f0_5']} "
                    f"expected={metrics['expected_rule_occurrences']}"
                )
    occurrence = report.get("source_occurrence_expectations")
    if occurrence:
        print("  occurrence-level expectations:")
        print(f"    strict precision: {occurrence['precision']}")
        print(f"    strict recall: {occurrence['recall']}")
        print(f"    strict F0.5: {occurrence['f0_5']}")
        print(f"    strict F1: {human_metric(occurrence['f1'])}")
        print(
            f"    strict TP/FP/FN/TN: {occurrence['tp']}/{occurrence['fp']}/"
            f"{occurrence['fn']}/{human_metric(occurrence['tn'])}"
        )
        print(
            f"    location precision/recall: {occurrence['location_precision']}/"
            f"{occurrence['location_recall']}"
        )
        print(
            f"    rule accuracy: {occurrence['rule_accuracy']} "
            f"({occurrence['rule_correct']}/{occurrence['rule_evaluable_location_matches']})"
        )
        print(
            f"    replacement accuracy: {occurrence['replacement_accuracy']} "
            f"({occurrence['replacement_correct']}/{occurrence['replacement_evaluable']})"
        )
    audit = report.get("source_diagnostic_audit")
    if audit:
        print("  source diagnostic audit:")
        for verdict, count in audit["diagnostics_by_verdict"].items():
            print(f"    {verdict}: {count}")
        print(f"    missing expectations: {len(audit['missing_expectations'])}")
    gate = report.get("gate")
    if gate and gate["enabled"]:
        print(f"  release gate: {'passed' if gate['passed'] else 'failed'}")
        for check in gate["checks"]:
            print(
                f"    {check['metric']}: {check['actual']} {check['comparator']} {check['threshold']} -> "
                f"{'pass' if check['passed'] else 'fail'}"
            )
    print("  runtime:")
    for key, value in report["runtime"].items():
        print(f"    {key}: {value}")
    print("  top source rule ids:")
    for rule_id, count in report["top_source_rule_ids"]:
        print(f"    {rule_id}: {count}")
    print("  top corrected-target rule ids:")
    for rule_id, count in report["top_target_rule_ids"]:
        print(f"    {rule_id}: {count}")
    print("  source issues by dataset label:")
    for label, count in report["source_issues_by_dataset_label"].items():
        print(f"    {label}: {count}")
    if report["unexpected_target_diagnostic_examples"]:
        print("  unexpected corrected-target diagnostic examples:")
        for example in report["unexpected_target_diagnostic_examples"][:5]:
            print(f"    {example['id']}: {', '.join(example['rule_ids'])}")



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
    source_results = runner(sources, args, runtime)
    args.reused_identical_targets = sources == targets
    target_results = source_results if args.reused_identical_targets else runner(targets, args, runtime)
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
    if report["gate"]["enabled"] and not report["gate"]["passed"]:
        print("Benchmark gate failed:", file=sys.stderr)
        for failure in report["gate"]["failures"]:
            print(f"  - {failure}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
