#!/usr/bin/env python3
"""Measure Orthos `fix` quality against exact correction contracts and clean controls."""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import subprocess
import tempfile
from pathlib import Path
from typing import Any, Callable, Iterable

ROOT = Path(__file__).resolve().parents[2]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path)
    parser.add_argument("--checker-bin", type=Path, default=Path("target/debug/orthos"))
    parser.add_argument("--rules", type=Path, default=Path("rules"))
    parser.add_argument("--morph-lexicon", type=Path)
    parser.add_argument("--profile", default="strict")
    parser.add_argument(
        "--mode",
        choices=("tree", "process"),
        default="tree",
        help="Use batched fix-tree passes (default) or one fix process per record.",
    )
    parser.add_argument(
        "--jobs",
        type=int,
        default=4,
        help="Parallelism for fix-tree or independent fix subprocesses (default: 4).",
    )
    parser.add_argument(
        "--skip-idempotence",
        action="store_true",
        help="Skip the second fix pass. By default every record is checked for idempotence.",
    )
    parser.add_argument("--output", type=Path, default=Path("reports/eval/fixability-report.json"))
    return parser.parse_args()


def resolve(path: Path) -> Path:
    return path if path.is_absolute() else ROOT / path


def read_records(path: Path) -> list[dict[str, Any]]:
    records = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]
    if not records:
        raise SystemExit("no records found")
    return records


def primary_target(record: dict[str, Any]) -> str:
    correction = record.get("correction")
    if isinstance(correction, str):
        return correction
    targets = record.get("targets")
    if isinstance(targets, list):
        for target in targets:
            if isinstance(target, str):
                return target
    raise ValueError(f"record {record.get('id')!r} has no string correction/target")


def reference_targets(record: dict[str, Any], primary: str) -> list[str]:
    values: list[str] = []
    correction = record.get("correction")
    if isinstance(correction, str):
        values.append(correction)
    targets = record.get("targets")
    if isinstance(targets, list):
        values.extend(target for target in targets if isinstance(target, str))
    unique: list[str] = []
    for value in values:
        if value != primary and value not in unique:
            unique.append(value)
    return unique


def fix_base_command(args: argparse.Namespace, subcommand: str) -> list[str]:
    command = [
        str(resolve(args.checker_bin)),
        subcommand,
        "--rules",
        str(resolve(args.rules)),
        "--profile",
        args.profile,
    ]
    if args.morph_lexicon is not None:
        command.extend(["--morph-lexicon", str(resolve(args.morph_lexicon))])
    return command


def parse_machine_object(raw: str, context: str) -> dict[str, Any]:
    try:
        value = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise RuntimeError(f"{context} did not emit valid JSON: {exc}") from exc
    if not isinstance(value, dict):
        raise RuntimeError(f"{context} emitted a non-object JSON value")
    return value


def fix_text_machine(args: argparse.Namespace, text: str) -> tuple[str, dict[str, Any], str]:
    command = fix_base_command(args, "fix") + ["--format", "json", "--quiet"]
    proc = subprocess.run(
        command,
        cwd=ROOT,
        input=text,
        capture_output=True,
        text=True,
        check=True,
    )
    payload = parse_machine_object(proc.stdout, "orthos fix --format json")
    fixed = payload.get("text")
    if not isinstance(fixed, str):
        raise RuntimeError("orthos fix --format json payload has no string `text`")
    return fixed, payload, proc.stderr.strip()


def parse_jsonl_rows(raw: str, context: str) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    for line_number, line in enumerate(raw.splitlines(), 1):
        if not line.strip():
            continue
        row = parse_machine_object(line, f"{context} line {line_number}")
        rows.append(row)
    return rows


def fix_tree_pass(
    args: argparse.Namespace, root: Path, paths: list[Path]
) -> list[tuple[str, dict[str, Any], str]]:
    command = fix_base_command(args, "fix-tree")
    command[2:2] = [str(root)]
    command.extend(
        [
            "--in-place",
            "--extension",
            "md",
            "--format",
            "jsonl",
            "--quiet",
            "--jobs",
            str(args.jobs),
        ]
    )
    proc = subprocess.run(
        command,
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    rows = parse_jsonl_rows(proc.stdout, "orthos fix-tree --format jsonl")
    by_path: dict[str, dict[str, Any]] = {}
    for row in rows:
        path = row.get("path")
        if isinstance(path, str):
            by_path[str(Path(path).resolve())] = row
    if len(by_path) != len(paths):
        raise RuntimeError(
            f"orthos fix-tree emitted {len(by_path)} path rows for {len(paths)} records"
        )
    log = proc.stderr.strip()
    results: list[tuple[str, dict[str, Any], str]] = []
    for path in paths:
        payload = by_path.get(str(path.resolve()))
        if payload is None:
            raise RuntimeError(f"orthos fix-tree omitted machine row for {path}")
        results.append((path.read_text(encoding="utf-8"), payload, log))
    return results


def fix_texts_tree(
    args: argparse.Namespace, records: list[dict[str, Any]]
) -> tuple[list[tuple[str, dict[str, Any], str]], list[tuple[str, dict[str, Any], str]] | None]:
    with tempfile.TemporaryDirectory(prefix="orthos-fixability-") as tmpdir:
        root = Path(tmpdir)
        paths: list[Path] = []
        for index, record in enumerate(records):
            path = root / f"{index:06d}.md"
            path.write_text(str(record.get("input", "")), encoding="utf-8")
            paths.append(path)
        first = fix_tree_pass(args, root, paths)
        second = None if args.skip_idempotence else fix_tree_pass(args, root, paths)
        return first, second


def run_process_pass(
    args: argparse.Namespace, texts: Iterable[str]
) -> list[tuple[str, dict[str, Any], str]]:
    with ThreadPoolExecutor(max_workers=args.jobs) as executor:
        return list(executor.map(lambda text: fix_text_machine(args, text), texts))


def as_nonnegative_int(value: Any) -> int:
    return value if isinstance(value, int) and value >= 0 else 0


def fix_evidence_proxy(payload: dict[str, Any]) -> bool:
    """Weak fix-workflow evidence that the checker produced something actionable/skippable.

    The fix machine schema does not expose the complete raw diagnostic set. Applied
    fixes, stage-fix rows, or skipped-fix rows therefore indicate detection-like
    evidence but are deliberately reported as a proxy, never as detection recall.
    """

    skipped = payload.get("skipped")
    stage_fixes = payload.get("stage_fixes")
    return (
        as_nonnegative_int(payload.get("applied_fixes")) > 0
        or isinstance(skipped, list)
        and bool(skipped)
        or isinstance(stage_fixes, list)
        and bool(stage_fixes)
    )


def rate(numerator: int, denominator: int) -> float | None:
    return numerator / denominator if denominator else None


def summarize_items(items: list[dict[str, Any]]) -> dict[str, Any]:
    dirty = [item for item in items if item["record_kind"] == "dirty"]
    clean = [item for item in items if item["record_kind"] == "clean"]
    required = [item for item in dirty if item["expected_auto_fix"]]
    idempotence = [item for item in items if item["idempotent"] is not None]

    exact_target = sum(item["exact_target_match"] for item in dirty)
    required_exact = sum(item["exact_target_match"] for item in required)
    dirty_unchanged = sum(not item["changed"] for item in dirty)
    wrong_target = sum(item["changed"] and not item["exact_target_match"] for item in dirty)
    documented_alternate = sum(item["documented_alternate_target_match"] for item in dirty)
    incorrect_alternate = sum(item["incorrect_alternate_correction"] for item in dirty)
    clean_preserved = sum(not item["changed"] for item in clean)
    clean_changed = len(clean) - clean_preserved
    idempotent = sum(item["idempotent"] is True for item in idempotence)
    detected_noop_proxy = sum(item["detection_but_fix_did_nothing_proxy"] for item in dirty)
    unchanged_without_evidence = sum(
        (not item["changed"]) and (not item["fix_evidence_proxy"]) for item in dirty
    )

    return {
        "records": len(items),
        "exact": {
            "dirty_total": len(dirty),
            "expected_auto_fixable": len(required),
            "advisory_dirty": len(dirty) - len(required),
            "exact_target_reached": exact_target,
            "exact_target_rate": rate(exact_target, len(dirty)),
            "expected_fix_exact_successes": required_exact,
            "expected_fix_success_rate": rate(required_exact, len(required)),
            "dirty_unchanged": dirty_unchanged,
            "dirty_changed_but_wrong_target": wrong_target,
            "documented_alternate_target_reached": documented_alternate,
            "incorrect_alternate_correction": incorrect_alternate,
            "clean_total": len(clean),
            "clean_preserved": clean_preserved,
            "clean_changed_harmful_edit": clean_changed,
            "clean_preservation_rate": rate(clean_preserved, len(clean)),
            "overcorrection_rate": rate(clean_changed, len(clean)),
            "idempotence_evaluated": len(idempotence),
            "idempotent_records": idempotent,
            "idempotence_rate": rate(idempotent, len(idempotence)),
        },
        "proxy": {
            "detection_but_fix_did_nothing": detected_noop_proxy,
            "dirty_unchanged_without_fix_evidence": unchanged_without_evidence,
        },
    }


def normalized_string_values(value: Any) -> list[str]:
    if isinstance(value, str):
        return [value] if value else []
    if isinstance(value, list):
        return [item for item in value if isinstance(item, str) and item]
    return []


def grouped_breakdown(
    items: list[dict[str, Any]], values_for: Callable[[dict[str, Any]], list[str]]
) -> dict[str, dict[str, Any]]:
    grouped: dict[str, list[dict[str, Any]]] = {}
    for item in items:
        for value in dict.fromkeys(values_for(item)):
            grouped.setdefault(value, []).append(item)
    return {key: summarize_items(grouped[key]) for key in sorted(grouped)}


def build_breakdowns(items: list[dict[str, Any]]) -> dict[str, Any]:
    return {
        "coverage": {
            "dataset_records": sum(bool(item["dataset"]) for item in items),
            "labeled_records": sum(bool(item["labels"]) for item in items),
            "expected_rule_records": sum(bool(item["expected_rule_ids"]) for item in items),
            "task_records": sum(bool(item["task"]) for item in items),
        },
        "by_dataset": grouped_breakdown(items, lambda item: [item["dataset"]] if item["dataset"] else []),
        "by_label": grouped_breakdown(items, lambda item: item["labels"]),
        "by_expected_rule": grouped_breakdown(items, lambda item: item["expected_rule_ids"]),
        "by_task": grouped_breakdown(items, lambda item: item["task"]),
    }


def compact_machine_details(payload: dict[str, Any]) -> dict[str, Any]:
    skipped = payload.get("skipped")
    stage_fixes = payload.get("stage_fixes")
    return {
        "applied_fixes": as_nonnegative_int(payload.get("applied_fixes")),
        "stages": as_nonnegative_int(payload.get("stages")),
        "skipped_fixes": len(skipped) if isinstance(skipped, list) else 0,
        "source_sha256": payload.get("source_sha256"),
        "result_sha256": payload.get("result_sha256"),
        "stage_fixes": stage_fixes if isinstance(stage_fixes, list) else [],
        "skipped": skipped if isinstance(skipped, list) else [],
    }


def main() -> int:
    args = parse_args()
    if args.jobs < 1:
        raise SystemExit("--jobs must be positive")
    records = read_records(resolve(args.input))

    targets: list[str] = []
    for record in records:
        try:
            targets.append(primary_target(record))
        except ValueError as exc:
            raise SystemExit(str(exc)) from exc

    dirty_records = [
        record for record, target in zip(records, targets, strict=True) if str(record.get("input", "")) != target
    ]
    unmarked = [
        str(record.get("id", ""))
        for record in dirty_records
        if not isinstance((record.get("metadata") or {}).get("expected_auto_fix"), bool)
    ]
    if unmarked:
        raise SystemExit(
            "dirty records without boolean metadata.expected_auto_fix: " + ", ".join(unmarked)
        )

    if args.mode == "tree":
        first_results, second_results = fix_texts_tree(args, records)
    else:
        inputs = [str(record.get("input", "")) for record in records]
        first_results = run_process_pass(args, inputs)
        second_results = None
        if not args.skip_idempotence:
            second_results = run_process_pass(args, [result[0] for result in first_results])

    items: list[dict[str, Any]] = []
    for index, (record, target, first) in enumerate(zip(records, targets, first_results, strict=True)):
        source = str(record.get("input", ""))
        fixed, payload, log = first
        dirty = source != target
        metadata = record.get("metadata") if isinstance(record.get("metadata"), dict) else {}
        expected_auto_fix = bool(metadata.get("expected_auto_fix")) if dirty else False
        alternatives = reference_targets(record, target)
        changed = fixed != source
        exact_target_match = fixed == target
        documented_alternate = dirty and changed and not exact_target_match and fixed in alternatives
        incorrect_alternate = dirty and changed and not exact_target_match and not documented_alternate
        evidence = fix_evidence_proxy(payload)
        second_fixed = None
        idempotent: bool | None = None
        if second_results is not None:
            second_fixed = second_results[index][0]
            idempotent = second_fixed == fixed

        item = {
            "id": str(record.get("id", "")),
            "dataset": record.get("dataset") if isinstance(record.get("dataset"), str) else "",
            "labels": normalized_string_values(record.get("labels")),
            "task": normalized_string_values(record.get("task")),
            "expected_rule_ids": normalized_string_values(metadata.get("expected_rule_ids")),
            "record_kind": "dirty" if dirty else "clean",
            "expected_auto_fix": expected_auto_fix,
            "changed": changed,
            "exact_target_match": exact_target_match,
            "documented_alternate_target_match": documented_alternate,
            "incorrect_alternate_correction": incorrect_alternate,
            "harmful_clean_edit": (not dirty) and changed,
            "fix_evidence_proxy": evidence,
            "detection_but_fix_did_nothing_proxy": dirty and (not changed) and evidence,
            "idempotent": idempotent,
            "input": source,
            "target": target,
            "alternate_reference_targets": alternatives,
            "fixed": fixed,
            "second_fixed": second_fixed if idempotent is False else None,
            "fix_log": log,
            "machine": compact_machine_details(payload),
        }
        items.append(item)

    summary = summarize_items(items)
    exact = summary["exact"]
    proxy = summary["proxy"]
    required_failures = [
        item for item in items if item["expected_auto_fix"] and not item["exact_target_match"]
    ]
    harmful_edits = [item for item in items if item["harmful_clean_edit"]]
    idempotence_failures = [item for item in items if item["idempotent"] is False]
    gate_failures = []
    if required_failures:
        gate_failures.append("expected_auto_fix_exact_target_failure")
    if harmful_edits:
        gate_failures.append("clean_overcorrection")
    if idempotence_failures:
        gate_failures.append("non_idempotent_fix")

    report = {
        "schema_version": 2,
        "metric_semantics": {
            "exact": "String-equality outcome metrics against the primary correction, source text, documented alternate targets, and a second fix pass.",
            "proxy": "Fix-workflow evidence only. `detection_but_fix_did_nothing` requires an unchanged dirty record plus applied/stage/skipped fix evidence; it is not diagnostic recall or GEC precision/recall.",
            "alternate_target_note": "A documented alternate target match is exact string equality to `targets` other than the primary correction, but still fails an expected_auto_fix contract because that contract requires the primary correction exactly.",
            "breakdown_note": "Dataset/task groups use explicit record fields; label and expected-rule groups are multi-valued and therefore overlap. Rule grouping uses metadata.expected_rule_ids, not inferred or fired rules.",
        },
        "metrics": summary,
        "breakdowns": build_breakdowns(items),
        "gate": {
            "passed": not gate_failures,
            "failure_reasons": gate_failures,
            "required_exact_failure_ids": [item["id"] for item in required_failures],
            "harmful_clean_edit_ids": [item["id"] for item in harmful_edits],
            "non_idempotent_ids": [item["id"] for item in idempotence_failures],
        },
        "items": items,
        "configuration": {
            "input": str(resolve(args.input)),
            "checker_bin": str(resolve(args.checker_bin)),
            "rules": str(resolve(args.rules)),
            "profile": args.profile,
            "mode": args.mode,
            "jobs": args.jobs,
            "idempotence_measured": not args.skip_idempotence,
            "morph_lexicon": str(resolve(args.morph_lexicon)) if args.morph_lexicon is not None else None,
        },
        # Backward-compatible top-level fields used by existing orchestrators.
        "dirty_records": exact["dirty_total"],
        "required_auto_fix_records": exact["expected_auto_fixable"],
        "advisory_records": exact["advisory_dirty"],
        "exact_fixed_records": exact["exact_target_reached"],
        "exact_fix_rate": exact["exact_target_rate"] if exact["exact_target_rate"] is not None else 1.0,
        "required_exact_fixed_records": exact["expected_fix_exact_successes"],
        "required_exact_fix_rate": exact["expected_fix_success_rate"] if exact["expected_fix_success_rate"] is not None else 1.0,
        "required_failures": required_failures,
        "profile": args.profile,
        "mode": args.mode,
        "morph_lexicon": str(resolve(args.morph_lexicon)) if args.morph_lexicon is not None else None,
    }
    output = resolve(args.output)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(
        json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )

    print("Fix quality benchmark")
    print(
        f"  dirty exact target: {exact['exact_target_reached']}/{exact['dirty_total']}; "
        f"expected auto-fix: {exact['expected_fix_exact_successes']}/{exact['expected_auto_fixable']}"
    )
    print(
        f"  dirty unchanged: {exact['dirty_unchanged']}; wrong target after change: "
        f"{exact['dirty_changed_but_wrong_target']}"
    )
    print(
        f"  clean preserved: {exact['clean_preserved']}/{exact['clean_total']}; "
        f"harmful edits: {exact['clean_changed_harmful_edit']}"
    )
    print(
        f"  fix-evidence proxy, detected but no-op: {proxy['detection_but_fix_did_nothing']}"
    )
    if exact["idempotence_evaluated"]:
        print(
            f"  idempotent: {exact['idempotent_records']}/{exact['idempotence_evaluated']}"
        )
    if gate_failures:
        print("Fix quality benchmark gate failed: " + ", ".join(gate_failures))
        return 2
    print("Fix quality benchmark gate passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
