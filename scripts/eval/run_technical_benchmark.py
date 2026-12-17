#!/usr/bin/env python3
"""Run Orthos' practical technical-text quality gate on a local manifested corpus.

Pipeline:
1. import explicitly licensed/acknowledged clean technical prose;
2. require zero unexpected diagnostics on clean records;
3. create deterministic single-error variants;
4. require exact expected-rule matches and quiet corrected targets.

No network access or downloading is performed by this command.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Sequence

ROOT = Path(__file__).resolve().parents[2]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="Manifested technical corpus directory or zip")
    parser.add_argument("--work-dir", type=Path, default=ROOT / "reports" / "eval" / "technical")
    parser.add_argument("--rules", type=Path, default=Path("rules"))
    parser.add_argument("--checker-bin", type=Path, help="Compiled orthos binary; defaults to cargo run in benchmark_jsonl.py")
    parser.add_argument(
        "--morph-lexicon",
        type=Path,
        default=Path("data/lexicon/demo_morph.tsv"),
        help="Explicit morphology source; defaults to bundled demo morphology for deterministic fast gates",
    )
    parser.add_argument("--profile", default="strict", choices=("default", "chat", "strict", "typography-only", "grammar-research"))
    parser.add_argument("--max-variants-per-record", type=int, default=32)
    parser.add_argument("--include-latin-only", action="store_true")
    return parser.parse_args()


def run(command: Sequence[str]) -> None:
    print("+", " ".join(map(str, command)), flush=True)
    subprocess.run(command, cwd=ROOT, check=True)


def benchmark_command(args: argparse.Namespace, input_path: Path, report_path: Path) -> list[str]:
    command = [
        sys.executable,
        "scripts/eval/benchmark_jsonl.py",
        "--input",
        str(input_path),
        "--rules",
        str(args.rules),
        "--mode",
        "isolated-batch",
        "--profile",
        args.profile,
        "--enforce-exact-expectations",
        "--output",
        str(report_path),
    ]
    if args.checker_bin:
        command += ["--checker-bin", str(args.checker_bin)]
    if args.morph_lexicon:
        command += ["--morph-lexicon", str(args.morph_lexicon)]
    return command


def compact_metrics(path: Path) -> dict:
    report = json.loads(path.read_text(encoding="utf-8"))
    exact = report.get("source_exact_rule_expectations") or {}
    return {
        "examples": report["examples"],
        "diagnostics": report["source_diagnostics"],
        "corrected_target_diagnostics": report["target_diagnostics"],
        "exact_rule_precision": exact.get("rule_precision"),
        "exact_rule_recall": exact.get("rule_recall"),
        "fully_matched_records": exact.get("fully_matched_records"),
        "clean_control_false_positive_rate": exact.get("clean_control_false_positive_rate"),
    }


def main() -> int:
    args = parse_args()
    args.work_dir.mkdir(parents=True, exist_ok=True)
    clean = args.work_dir / "clean.jsonl"
    injected = args.work_dir / "injected.jsonl"
    clean_report = args.work_dir / "clean-report.json"
    injected_report = args.work_dir / "injected-report.json"
    injected_fixability_report = args.work_dir / "injected-fixability-report.json"
    summary_path = args.work_dir / "summary.json"

    import_command = [
        sys.executable,
        "scripts/import/technical_prose.py",
        "--input",
        str(args.input),
        "--output",
        str(clean),
    ]
    if args.include_latin_only:
        import_command.append("--include-latin-only")
    run(import_command)
    run(benchmark_command(args, clean, clean_report))

    run(
        [
            sys.executable,
            "scripts/eval/inject_technical_errors.py",
            "--input",
            str(clean),
            "--output",
            str(injected),
            "--max-variants-per-record",
            str(args.max_variants_per_record),
        ]
    )
    run(benchmark_command(args, injected, injected_report))
    fixability = None
    if args.checker_bin:
        run(
            [
                sys.executable,
                "scripts/eval/benchmark_fixability.py",
                "--input",
                str(injected),
                "--checker-bin",
                str(args.checker_bin),
                "--rules",
                str(args.rules),
                "--profile",
                args.profile,
                "--morph-lexicon",
                str(args.morph_lexicon),
                "--output",
                str(injected_fixability_report),
            ]
        )
        raw_fixability = json.loads(injected_fixability_report.read_text(encoding="utf-8"))
        fixability = {
            key: raw_fixability[key]
            for key in (
                "dirty_records",
                "required_auto_fix_records",
                "exact_fixed_records",
                "exact_fix_rate",
                "required_exact_fix_rate",
            )
        }

    summary = {
        "input": str(args.input),
        "profile": args.profile,
        "morph_lexicon": str(args.morph_lexicon),
        "clean": compact_metrics(clean_report),
        "injected": compact_metrics(injected_report),
        "injected_fixability": fixability,
    }
    summary_path.write_text(json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("Technical benchmark gate passed")
    print(json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
