#!/usr/bin/env python3
"""Measure whether Orthos `fix` reaches normalized corrections exactly."""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import subprocess
import tempfile
from pathlib import Path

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
        help="Use one fix-tree process (default) or one fix process per record.",
    )
    parser.add_argument(
        "--jobs",
        type=int,
        default=4,
        help="Number of independent orthos fix subprocesses to run in parallel (default: 4).",
    )
    parser.add_argument("--output", type=Path, default=Path("reports/eval/fixability-report.json"))
    return parser.parse_args()


def resolve(path: Path) -> Path:
    return path if path.is_absolute() else ROOT / path


def read_records(path: Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def fix_text(args: argparse.Namespace, text: str) -> tuple[str, str]:
    command = [
        str(resolve(args.checker_bin)),
        "fix",
        "--rules",
        str(resolve(args.rules)),
        "--profile",
        args.profile,
    ]
    if args.morph_lexicon is not None:
        command.extend(["--morph-lexicon", str(resolve(args.morph_lexicon))])
    proc = subprocess.run(
        command,
        cwd=ROOT,
        input=text,
        capture_output=True,
        text=True,
        check=True,
    )
    return proc.stdout, proc.stderr.strip()


def fix_texts_tree(args: argparse.Namespace, records: list[dict]) -> list[tuple[str, str]]:
    with tempfile.TemporaryDirectory(prefix="orthos-fixability-") as tmpdir:
        root = Path(tmpdir)
        paths: list[Path] = []
        for index, record in enumerate(records):
            path = root / f"{index:06d}.md"
            path.write_text(record["input"], encoding="utf-8")
            paths.append(path)
        command = [
            str(resolve(args.checker_bin)),
            "fix-tree",
            str(root),
            "--rules",
            str(resolve(args.rules)),
            "--profile",
            args.profile,
            "--in-place",
            "--extension",
            "md",
            "--format",
            "jsonl",
        ]
        if args.morph_lexicon is not None:
            command.extend(["--morph-lexicon", str(resolve(args.morph_lexicon))])
        proc = subprocess.run(
            command,
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        )
        log = proc.stderr.strip()
        return [(path.read_text(encoding="utf-8"), log) for path in paths]


def main() -> int:
    args = parse_args()
    if args.jobs < 1:
        raise SystemExit("--jobs must be positive")
    dirty = [r for r in read_records(resolve(args.input)) if r.get("input") != r.get("correction")]
    if not dirty:
        raise SystemExit("no dirty records found")

    unmarked = [r["id"] for r in dirty if not isinstance((r.get("metadata") or {}).get("expected_auto_fix"), bool)]
    if unmarked:
        raise SystemExit("dirty records without boolean metadata.expected_auto_fix: " + ", ".join(unmarked))

    items: list[dict] = []
    required_failures: list[dict] = []
    exact = 0
    required = 0
    advisory = 0
    required_exact = 0
    if args.mode == "tree":
        fixed_results = fix_texts_tree(args, dirty)
    else:
        with ThreadPoolExecutor(max_workers=args.jobs) as executor:
            fixed_results = list(
                executor.map(lambda record: fix_text(args, record["input"]), dirty)
            )
    for record, (fixed, log) in zip(dirty, fixed_results, strict=True):
        contract = bool(record["metadata"]["expected_auto_fix"])
        required += int(contract)
        advisory += int(not contract)
        matched = fixed == record["correction"]
        exact += int(matched)
        required_exact += int(contract and matched)
        item = {
            "id": record["id"],
            "required": contract,
            "exact_target_match": matched,
            "input": record["input"],
            "target": record["correction"],
            "fixed": fixed,
            "fix_log": log,
        }
        items.append(item)
        if contract and not matched:
            required_failures.append(item)

    report = {
        "dirty_records": len(dirty),
        "required_auto_fix_records": required,
        "advisory_records": advisory,
        "exact_fixed_records": exact,
        "exact_fix_rate": exact / len(dirty),
        "required_exact_fixed_records": required_exact,
        "required_exact_fix_rate": required_exact / required if required else 1.0,
        "required_failures": required_failures,
        "items": items,
        "profile": args.profile,
        "mode": args.mode,
        "morph_lexicon": str(resolve(args.morph_lexicon)) if args.morph_lexicon is not None else None,
    }
    output = resolve(args.output)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    print(
        "Fixability benchmark: "
        f"{exact}/{len(dirty)} dirty records reach the exact target; "
        f"required {required_exact}/{required}."
    )
    if required_failures:
        for item in required_failures[:20]:
            print(f"  FAIL {item['id']}: {item['fixed']!r} != {item['target']!r}")
        return 2
    print("Fixability benchmark gate passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
