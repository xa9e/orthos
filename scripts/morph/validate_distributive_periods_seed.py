#!/usr/bin/env python3
"""Validate data/grammar/distributive_periods.seed.tsv."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path


def normalize(value: str) -> str:
    return value.casefold().replace("ё", "е")


def validate(path: Path) -> list[str]:
    errors: list[str] = []
    seen: set[tuple[str, str]] = set()
    for line_number, raw_line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        columns = raw_line.split("\t")
        if len(columns) != 4:
            errors.append(f"line {line_number}: expected 4 columns, got {len(columns)}")
            continue
        determiner, period, source_id, note = [column.strip() for column in columns]
        if not determiner:
            errors.append(f"line {line_number}: empty determiner")
        if not period:
            errors.append(f"line {line_number}: empty period")
        if not source_id:
            errors.append(f"line {line_number}: empty source_id")
        if not note:
            errors.append(f"line {line_number}: empty note")
        key = (normalize(determiner), normalize(period))
        if key in seen:
            errors.append(f"line {line_number}: duplicate determiner/period pair {key!r}")
        seen.add(key)
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "path",
        nargs="?",
        default="data/grammar/distributive_periods.seed.tsv",
        type=Path,
    )
    args = parser.parse_args(argv)
    errors = validate(args.path)
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1
    print(f"ok: {args.path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
