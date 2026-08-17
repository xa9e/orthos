#!/usr/bin/env python3
"""Require Orthos' own Russian Markdown documentation to be quiet in strict mode."""

from __future__ import annotations

import argparse
import json
import subprocess
from collections import Counter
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
    parser.add_argument("--output", type=Path, default=Path("reports/eval/self-doc-report.json"))
    parser.add_argument("--root", type=Path, default=ROOT, help="Repository root to scan")
    return parser.parse_args()


def russian_markdown_files(root: Path) -> list[Path]:
    files: list[Path] = []
    readme = root / "README.ru.md"
    if readme.is_file():
        files.append(readme)
    docs = root / "docs"
    if docs.is_dir():
        files.extend(sorted(docs.rglob("*.ru.md")))
    return files


def checker_command(args: argparse.Namespace, paths: list[Path]) -> list[str]:
    checker = args.checker_bin
    if not checker.is_absolute():
        checker = ROOT / checker
    rules = args.rules
    if not rules.is_absolute():
        rules = ROOT / rules
    command = [str(checker), "check-tree", *(str(path) for path in paths)]
    command.extend(
        [
            "--rules",
            str(rules),
            "--profile",
            args.profile,
            "--format",
            "jsonl",
        ]
    )
    if args.morph_lexicon is not None:
        morph = args.morph_lexicon
        if not morph.is_absolute():
            morph = ROOT / morph
        command.extend(["--morph-lexicon", str(morph)])
    return command


def main() -> int:
    args = parse_args()
    root = args.root.resolve()
    files = russian_markdown_files(root)
    if not files:
        raise SystemExit(f"no Russian Markdown files found below {root}")

    proc = subprocess.run(
        checker_command(args, files),
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    reports = [json.loads(line) for line in proc.stdout.splitlines() if line.strip()]
    if len(reports) != len(files):
        raise SystemExit(
            f"checker returned {len(reports)} file reports for {len(files)} requested files"
        )

    diagnostics: list[dict] = []
    for report in reports:
        path = Path(report["path"])
        if not path.is_absolute():
            path = (ROOT / path).resolve()
        try:
            relative_path = path.relative_to(root)
        except ValueError as error:
            raise SystemExit(f"checker reported a path outside benchmark root: {path}") from error
        diagnostics.extend(
            {"file": str(relative_path), **issue} for issue in report["issues"]
        )

    by_rule = Counter(item.get("rule_id", "<unknown>") for item in diagnostics)
    report = {
        "files": len(files),
        "diagnostics": len(diagnostics),
        "profile": args.profile,
        "morph_lexicon": str(args.morph_lexicon) if args.morph_lexicon is not None else None,
        "by_rule": dict(sorted(by_rule.items())),
        "items": diagnostics,
    }
    output = args.output
    if not output.is_absolute():
        output = ROOT / output
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(
        json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )

    print(f"Self-doc benchmark: {len(files)} files, {len(diagnostics)} diagnostics")
    if diagnostics:
        for item in diagnostics[:20]:
            start = item.get("start") or {}
            print(f"  {item['file']}:{start.get('line', '?')} {item.get('rule_id', '<unknown>')}")
        return 2
    print("Self-doc benchmark gate passed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
