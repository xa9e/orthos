#!/usr/bin/env python3
"""Gate clean self-docs plus deterministic injected-error detection and repair."""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checker-bin", type=Path, default=Path("target/debug/orthos"))
    parser.add_argument("--rules", type=Path, default=Path("rules"))
    parser.add_argument(
        "--morph-lexicon",
        type=Path,
        default=Path("data/lexicon/demo_morph.tsv"),
        help="Explicit morphology source; defaults to bundled demo morphology for deterministic gates",
    )
    parser.add_argument("--profile", default="strict")
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--work-dir", type=Path, default=Path("reports/eval/self-doc-injected"))
    parser.add_argument("--max-variants-per-record", type=int, default=32)
    parser.add_argument("--fix-jobs", type=int, default=6)
    return parser.parse_args()


def resolve(path: Path) -> Path:
    return path if path.is_absolute() else ROOT / path


def run(command: list[str]) -> None:
    print("+", " ".join(command), flush=True)
    subprocess.run(command, cwd=ROOT, check=True)


def benchmark(args: argparse.Namespace, input_path: Path, output_path: Path) -> None:
    run([
        sys.executable,
        "scripts/eval/benchmark_jsonl.py",
        "--input", str(input_path),
        "--checker-bin", str(resolve(args.checker_bin)),
        "--rules", str(resolve(args.rules)),
        "--mode", "isolated-batch",
        "--profile", args.profile,
        "--morph-lexicon", str(resolve(args.morph_lexicon)),
        "--enforce-exact-expectations",
        "--output", str(output_path),
    ])


def main() -> int:
    args = parse_args()
    work = resolve(args.work_dir)
    work.mkdir(parents=True, exist_ok=True)
    clean = work / "clean.jsonl"
    injected = work / "injected.jsonl"
    clean_report = work / "clean-report.json"
    injected_report = work / "injected-report.json"
    fix_report = work / "injected-fixability-report.json"
    summary_path = work / "summary.json"

    run([
        sys.executable,
        "scripts/eval/export_self_doc_jsonl.py",
        "--root", str(args.root.resolve()),
        "--output", str(clean),
    ])
    benchmark(args, clean, clean_report)
    run([
        sys.executable,
        "scripts/eval/inject_technical_errors.py",
        "--input", str(clean),
        "--output", str(injected),
        "--max-variants-per-record", str(args.max_variants_per_record),
    ])
    benchmark(args, injected, injected_report)
    run([
        sys.executable,
        "scripts/eval/benchmark_fixability.py",
        "--input", str(injected),
        "--checker-bin", str(resolve(args.checker_bin)),
        "--rules", str(resolve(args.rules)),
        "--profile", args.profile,
        "--morph-lexicon", str(resolve(args.morph_lexicon)),
        "--jobs", str(args.fix_jobs),
        "--output", str(fix_report),
    ])

    clean_data = json.loads(clean_report.read_text(encoding="utf-8"))
    injected_data = json.loads(injected_report.read_text(encoding="utf-8"))
    fix_data = json.loads(fix_report.read_text(encoding="utf-8"))
    summary = {
        "morph_lexicon": str(args.morph_lexicon),
        "clean_records": clean_data["examples"],
        "clean_diagnostics": clean_data["source_diagnostics"],
        "injected_records": injected_data["examples"],
        "injected_rule_precision": injected_data["source_exact_rule_expectations"]["rule_precision"],
        "injected_rule_recall": injected_data["source_exact_rule_expectations"]["rule_recall"],
        "injected_target_diagnostics": injected_data["target_diagnostics"],
        "injected_exact_fix_rate": fix_data["exact_fix_rate"],
        "injected_required_fix_rate": fix_data["required_exact_fix_rate"],
    }
    summary_path.write_text(json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("Self-doc injected benchmark gate passed")
    print(json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
