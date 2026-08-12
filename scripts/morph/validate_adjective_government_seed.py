#!/usr/bin/env python3
"""Validate the committed adjective-government seed lexicon."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path


ALLOWED_CASES = {"nom", "gen", "dat", "acc", "ins", "prep", "part", "loc"}
ALLOWED_KINDS = {"direct_object", "prepositional_object"}


def validate(path: Path) -> list[str]:
    errors: list[str] = []
    seen: set[tuple[str, str, str]] = set()
    for line_number, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        columns = [value.strip() for value in raw.split("\t")]
        if len(columns) != 6:
            errors.append(f"line {line_number}: expected 6 tab-separated columns, got {len(columns)}")
            continue
        lemma, kind, preposition, cases_raw, source_id, note = columns
        normalized = lemma.casefold()
        if not lemma:
            errors.append(f"line {line_number}: empty lemma")
        if kind not in ALLOWED_KINDS:
            errors.append(f"line {line_number}: unsupported complement kind {kind!r}")
        if kind == "direct_object" and preposition:
            errors.append(f"line {line_number}: direct_object must not specify a preposition")
        if kind == "prepositional_object" and not preposition:
            errors.append(f"line {line_number}: prepositional_object requires a preposition")
        key = (normalized, kind, preposition.casefold())
        if key in seen:
            errors.append(f"line {line_number}: duplicate adjective-government frame {key!r}")
        seen.add(key)
        cases = {case.strip() for case in cases_raw.split("|") if case.strip()}
        if not cases:
            errors.append(f"line {line_number}: empty allowed_cases")
        for case in sorted(cases - ALLOWED_CASES):
            errors.append(f"line {line_number}: unsupported case {case!r}")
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
        type=Path,
        default=Path("data/grammar/adjective_government.seed.tsv"),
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
