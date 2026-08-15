#!/usr/bin/env python3
"""Export the repository's Russian Markdown docs as explicit clean JSONL records."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "import"))
from common import make_record, write_jsonl  # noqa: E402


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--output", required=True, type=Path)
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


def records(root: Path):
    for path in russian_markdown_files(root):
        relative = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8")
        yield make_record(
            record_id=f"self-doc/{relative}",
            dataset="orthos-self-doc",
            source_file=relative,
            input_text=text,
            correction=text,
            labels=["technical", "markdown", "clean-reference", "self-doc"],
            metadata={
                "expected_rule_ids": [],
                "clean_reference": True,
                "self_dogfood": True,
            },
        )


def main() -> int:
    args = parse_args()
    root = args.root.resolve()
    count = write_jsonl(records(root), args.output)
    if count == 0:
        raise SystemExit(f"no Russian Markdown files found below {root}")
    print(f"wrote {count} self-doc clean records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
