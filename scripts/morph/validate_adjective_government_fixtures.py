#!/usr/bin/env python3
"""Validate one executable fixture per adjective-government frame."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path


VALID_KINDS = {"direct_object", "prepositional_object"}


def _frame_key(
    lemma: str,
    kind: str,
    preposition: str,
) -> tuple[str, str, str]:
    return lemma.casefold().strip(), kind.strip(), preposition.casefold().strip()


def validate(seed_path: Path, fixture_path: Path) -> list[str]:
    errors: list[str] = []
    seed_keys: set[tuple[str, str, str]] = set()
    fixture_keys: set[tuple[str, str, str]] = set()

    for line_number, raw in enumerate(seed_path.read_text(encoding="utf-8").splitlines(), 1):
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        values = [value.strip() for value in raw.split("\t")]
        if len(values) != 6:
            errors.append(f"seed line {line_number}: expected 6 columns, got {len(values)}")
            continue
        lemma, kind, preposition = values[:3]
        key = _frame_key(lemma, kind, preposition)
        if not lemma:
            errors.append(f"seed line {line_number}: empty lemma")
        if kind not in VALID_KINDS:
            errors.append(f"seed line {line_number}: unsupported complement kind {kind!r}")
        if kind == "direct_object" and preposition:
            errors.append(f"seed line {line_number}: direct_object must not specify a preposition")
        if kind == "prepositional_object" and not preposition:
            errors.append(f"seed line {line_number}: prepositional_object requires a preposition")
        if key in seed_keys:
            errors.append(f"seed line {line_number}: duplicate frame {key!r}")
        seed_keys.add(key)

    for line_number, raw in enumerate(fixture_path.read_text(encoding="utf-8").splitlines(), 1):
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        values = [value.strip() for value in raw.split("\t")]
        if len(values) != 6:
            errors.append(f"fixture line {line_number}: expected 6 columns, got {len(values)}")
            continue
        lemma, kind, preposition, valid_text, invalid_text, invalid_excerpt = values
        key = _frame_key(lemma, kind, preposition)
        if not lemma:
            errors.append(f"fixture line {line_number}: empty lemma")
        if kind not in VALID_KINDS:
            errors.append(f"fixture line {line_number}: unsupported complement kind {kind!r}")
        if kind == "direct_object" and preposition:
            errors.append(f"fixture line {line_number}: direct_object must not specify a preposition")
        if kind == "prepositional_object" and not preposition:
            errors.append(f"fixture line {line_number}: prepositional_object requires a preposition")
        if key in fixture_keys:
            errors.append(f"fixture line {line_number}: duplicate frame {key!r}")
        fixture_keys.add(key)
        if not valid_text or not invalid_text or not invalid_excerpt:
            errors.append(f"fixture line {line_number}: fixture text columns must be non-empty")
        if valid_text == invalid_text:
            errors.append(f"fixture line {line_number}: valid and invalid text must differ")
        if invalid_excerpt and invalid_excerpt not in invalid_text:
            errors.append(
                f"fixture line {line_number}: invalid excerpt {invalid_excerpt!r} is not inside invalid text"
            )

    missing = sorted(seed_keys - fixture_keys)
    extra = sorted(fixture_keys - seed_keys)
    if missing:
        errors.append(f"missing adjective-government fixtures: {missing}")
    if extra:
        errors.append(f"fixtures without adjective-government seed rows: {extra}")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("seed", type=Path)
    parser.add_argument("fixtures", type=Path)
    args = parser.parse_args(argv)
    errors = validate(args.seed, args.fixtures)
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1
    print("adjective-government fixtures are valid")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
