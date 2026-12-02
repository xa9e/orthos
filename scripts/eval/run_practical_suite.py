#!/usr/bin/env python3
"""Audit and run the manifested full practical evaluation suite.

Structural corpus gates are always evaluated first. Detector quality is observational
by default; use --quality-gates to opt into per-slice benchmark gate configs.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from scripts.eval.suite_orchestration import ManifestError, audit_suite, load_manifest  # noqa: E402
from scripts.eval.suite_orchestration.runner import run_quality_suite  # noqa: E402

DEFAULT_MANIFEST = ROOT / "testdata/fixtures/eval/practical-suite.manifest.json"
DEFAULT_REPORTS_DIR = ROOT / "reports/eval/practical-suite"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("audit", "full"), help="Structural-only audit or full structural + quality run")
    parser.add_argument("--manifest", type=Path, default=DEFAULT_MANIFEST)
    parser.add_argument("--output", type=Path, help="Write deterministic suite summary JSON")
    parser.add_argument("--format", choices=("human", "json"), default="human")
    parser.add_argument("--reports-dir", type=Path, default=DEFAULT_REPORTS_DIR)
    parser.add_argument("--jobs", type=int, default=1, help="Maximum concurrent quality slices; requires --checker-bin when >1")
    parser.add_argument("--checker-bin", type=Path, help="Compiled orthos-compatible checker binary")
    parser.add_argument("--rules", type=Path, default=ROOT / "rules")
    parser.add_argument(
        "--morph-lexicon",
        type=Path,
        help="Override the manifest/default morphology lexicon for every quality slice",
    )
    parser.add_argument(
        "--no-deduplicate-documents",
        action="store_true",
        help="Disable exact document reuse in isolated JSONL quality slices.",
    )
    parser.add_argument(
        "--quality-gates",
        action="store_true",
        help="Opt into manifest quality gate configs. Without this, genuine FP/FN remain observational corpus results.",
    )
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    if args.command == "full" and args.jobs > 1 and args.checker_bin is None:
        parser.error("--jobs > 1 requires --checker-bin")
    return args


def _write_summary(report: dict[str, Any], output: Path | None) -> None:
    if output is None:
        return
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def _print_human(report: dict[str, Any]) -> None:
    totals = report["totals"]
    print(f"suite={report['suite']}")
    print(
        "records="
        f"{totals['total_records']} valid={totals['valid_records']} malformed={totals['malformed_records']} "
        f"clean={totals['clean_records']} dirty={totals['dirty_records']}"
    )
    print("datasets=" + json.dumps(report["counts"]["datasets"], ensure_ascii=False, sort_keys=True, separators=(",", ":")))
    print("domains=" + json.dumps(report["counts"]["domains"], ensure_ascii=False, sort_keys=True, separators=(",", ":")))
    print("labels=" + json.dumps(report["counts"]["labels"], ensure_ascii=False, sort_keys=True, separators=(",", ":")))
    findings = report["findings"]
    print(
        "findings="
        f"duplicate_ids:{len(findings['duplicate_ids'])},"
        f"duplicate_texts:{len(findings['duplicate_texts'])},"
        f"dirty_without_correction:{len(findings['dirty_without_correction'])},"
        f"contradictory_clean_expectation:{len(findings['contradictory_clean_expectation'])},"
        f"missing_labels:{len(findings['missing_labels'])}"
    )
    gate = report["structural_gate"]
    print(f"structural_gate={'pass' if gate['passed'] else 'fail'}")
    if gate["failure_metrics"]:
        print("structural_failures=" + ",".join(gate["failure_metrics"]))
    quality = report.get("quality")
    if quality is not None:
        mode = "gated" if quality["quality_gates_enabled"] else "observational"
        print(f"quality={mode} status={'pass' if quality['passed'] else 'fail'}")
        for item in quality["slices"]:
            print(f"quality_slice={item['name']} status={item['status']} report={item.get('report', '-')}")


def main() -> int:
    args = parse_args()
    try:
        manifest = load_manifest(args.manifest, ROOT)
    except ManifestError as exc:
        print(f"Suite manifest error: {exc}", file=sys.stderr)
        return 1

    report = audit_suite(manifest)
    if args.command == "full" and report["structural_gate"]["passed"]:
        report["quality"] = run_quality_suite(
            manifest,
            reports_dir=args.reports_dir,
            checker_bin=args.checker_bin,
            rules=args.rules,
            morph_lexicon=args.morph_lexicon,
            quality_gates=args.quality_gates,
            no_deduplicate_documents=args.no_deduplicate_documents,
            jobs=args.jobs,
        )
    _write_summary(report, args.output)
    if args.format == "json":
        print(json.dumps(report, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
    else:
        _print_human(report)

    if not report["structural_gate"]["passed"]:
        return 2
    quality = report.get("quality")
    if quality is not None and not quality["passed"]:
        return 3
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
