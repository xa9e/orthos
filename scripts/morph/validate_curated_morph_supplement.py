#!/usr/bin/env python3
"""Validate the built-in curated morphology supplement."""

from __future__ import annotations

import argparse
import sys
from collections import defaultdict
from pathlib import Path

EXPECTED_SOURCE = "project.curated_morph_supplement"
EXPECTED_SIGNATURES = {
    (number, case)
    for number in ("sing", "plur")
    for case in ("nom", "gen", "dat", "acc", "ins", "prep")
}
CASE_ALIASES = {
    "nom": "nom", "nomn": "nom", "nominative": "nom",
    "gen": "gen", "gent": "gen", "genitive": "gen",
    "dat": "dat", "datv": "dat", "dative": "dat",
    "acc": "acc", "accs": "acc", "accusative": "acc",
    "ins": "ins", "ablt": "ins", "instrumental": "ins",
    "prep": "prep", "loct": "prep", "prepositional": "prep",
}


def parse_features(raw: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for item in raw.split("|"):
        item = item.strip()
        if not item:
            continue
        if "=" in item:
            key, value = item.split("=", 1)
            out[key.strip().lower()] = value.strip().lower()
        else:
            normalized = item.lower()
            if normalized in {"sing", "plur"}:
                out["number"] = normalized
            if normalized in CASE_ALIASES:
                out["case"] = CASE_ALIASES[normalized]
    if "case" in out:
        out["case"] = CASE_ALIASES.get(out["case"], out["case"])
    return out


def validate(path: Path) -> list[str]:
    errors: list[str] = []
    signatures: dict[str, set[tuple[str, str]]] = defaultdict(set)
    ids: dict[str, tuple[str, str]] = {}
    for line_number, raw_line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        columns = raw_line.split("\t")
        if len(columns) != 7:
            errors.append(f"line {line_number}: expected 7 columns, got {len(columns)}")
            continue
        form, lemma, pos, raw_features, lemma_id, paradigm_id, source_id = [column.strip() for column in columns]
        if not all((form, lemma, pos, raw_features, lemma_id, paradigm_id, source_id)):
            errors.append(f"line {line_number}: all columns must be non-empty")
            continue
        if pos.upper() != "NOUN":
            errors.append(f"line {line_number}: expected NOUN, got {pos!r}")
        if source_id != EXPECTED_SOURCE:
            errors.append(f"line {line_number}: unexpected source_id {source_id!r}")
        features = parse_features(raw_features)
        number = features.get("number")
        case = features.get("case")
        if number not in {"sing", "plur"} or case not in {signature[1] for signature in EXPECTED_SIGNATURES}:
            errors.append(f"line {line_number}: missing typed number/case")
            continue
        signatures[lemma].add((number, case))
        current_ids = (lemma_id, paradigm_id)
        if lemma in ids and ids[lemma] != current_ids:
            errors.append(f"line {line_number}: inconsistent ids for lemma {lemma!r}")
        ids[lemma] = current_ids
    for lemma, actual in sorted(signatures.items()):
        missing = sorted(EXPECTED_SIGNATURES - actual)
        if missing:
            errors.append(f"lemma {lemma!r}: missing signatures {missing!r}")
    if not signatures:
        errors.append("supplement contains no analyses")
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "path",
        nargs="?",
        default="data/lexicon/curated_morph_supplement.tsv",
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
