#!/usr/bin/env python3
"""Validate data/grammar/adjective_government.seed.tsv."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from scripts.morph.validate_verb_government_seed import VALID_CASES


def validate(path: Path) -> list[str]:
    errors: list[str] = []
    seen: set[str] = set()
    for line_number, raw_line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        columns = raw_line.split("\t")
        if len(columns) != 4:
            errors.append(f"line {line_number}: expected 4 columns, got {len(columns)}")
            continue
        lemma, cases, source_id, note = [column.strip() for column in columns]
        if not lemma:
            errors.append(f"line {line_number}: empty lemma")
        normalized = lemma.casefold().replace("ё", "е")
        if normalized in seen:
            errors.append(f"line {line_number}: duplicate adjective lemma {lemma!r}")
        seen.add(normalized)
        values = [value.strip() for value in cases.split("|") if value.strip()]
        if not values:
            errors.append(f"line {line_number}: empty cases")
        for value in values:
            if value not in VALID_CASES:
                errors.append(f"line {line_number}: unknown case {value!r}")
        if not source_id:
            errors.append(f"line {line_number}: empty source_id")
        if not note:
            errors.append(f"line {line_number}: empty note")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "path",
        nargs="?",
        default="data/grammar/adjective_government.seed.tsv",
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
