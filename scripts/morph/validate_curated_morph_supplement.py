#!/usr/bin/env python3
"""Validate the built-in curated morphology supplement."""

from __future__ import annotations

import argparse
import sys
from collections import defaultdict
from pathlib import Path

EXPECTED_SOURCE = "project.curated_morph_supplement"
SUPPORTED_POS = {"NOUN", "NPRO", "ADJ", "VERB", "PRTS", "GRND", "ADV"}
NOUN_SIGNATURES = {
    (number, case)
    for number in ("sing", "plur")
    for case in ("nom", "gen", "dat", "acc", "ins", "prep")
}
AGREEMENT_SIGNATURES = {
    ("sing", "masc"),
    ("sing", "fem"),
    ("sing", "neut"),
    ("plur", None),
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


def agreement_signature(features: dict[str, str]) -> tuple[str | None, str | None]:
    number = features.get("number")
    gender = None if number == "plur" else features.get("gender")
    return number, gender


def validate(path: Path) -> list[str]:
    errors: list[str] = []
    noun_signatures: dict[str, set[tuple[str, str]]] = defaultdict(set)
    agreement_signatures: dict[tuple[str, str], set[tuple[str | None, str | None]]] = defaultdict(set)
    ids: dict[str, tuple[str, str]] = {}
    analyses = 0

    for line_number, raw_line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        columns = raw_line.split("\t")
        if len(columns) != 7:
            errors.append(f"line {line_number}: expected 7 columns, got {len(columns)}")
            continue
        form, lemma, pos, raw_features, lemma_id, paradigm_id, source_id = [
            column.strip() for column in columns
        ]
        if not all((form, lemma, pos, lemma_id, paradigm_id, source_id)):
            errors.append(
                f"line {line_number}: form, lemma, pos, ids, and source must be non-empty"
            )
            continue
        analyses += 1
        pos = pos.upper()
        if pos not in SUPPORTED_POS:
            errors.append(f"line {line_number}: unsupported POS {pos!r}")
            continue
        if source_id != EXPECTED_SOURCE:
            errors.append(f"line {line_number}: unexpected source_id {source_id!r}")

        current_ids = (lemma_id, paradigm_id)
        if lemma in ids and ids[lemma] != current_ids:
            errors.append(f"line {line_number}: inconsistent ids for lemma {lemma!r}")
        ids[lemma] = current_ids
        features = parse_features(raw_features)

        if pos == "NOUN":
            number, case = features.get("number"), features.get("case")
            if number not in {"sing", "plur"} or case not in {item[1] for item in NOUN_SIGNATURES}:
                errors.append(f"line {line_number}: NOUN requires typed number/case")
            else:
                noun_signatures[paradigm_id].add((number, case))
        elif pos == "NPRO":
            if (
                features.get("number") not in {"sing", "plur"}
                or features.get("case") not in {item[1] for item in NOUN_SIGNATURES}
                or features.get("person") not in {"1", "2", "3"}
            ):
                errors.append(f"line {line_number}: NPRO requires typed number/case/person")
        elif pos in {"ADJ", "PRTS"}:
            if features.get("adj_form") != "short":
                errors.append(f"line {line_number}: {pos} supplement row must be short-form")
            signature = agreement_signature(features)
            if signature not in AGREEMENT_SIGNATURES:
                errors.append(f"line {line_number}: {pos} requires a typed agreement signature")
            else:
                agreement_signatures[(pos, paradigm_id)].add(signature)
        elif pos == "VERB" and features.get("tense") == "past":
            signature = agreement_signature(features)
            if signature not in AGREEMENT_SIGNATURES:
                errors.append(f"line {line_number}: past VERB requires a typed agreement signature")
            else:
                agreement_signatures[(pos, paradigm_id)].add(signature)
        elif pos == "GRND" and features.get("verb_form") != "gerund":
            errors.append(f"line {line_number}: GRND requires verb_form=gerund")

    for paradigm_id, actual in sorted(noun_signatures.items()):
        missing = sorted(NOUN_SIGNATURES - actual)
        if missing:
            errors.append(f"paradigm {paradigm_id!r}: missing signatures {missing!r}")
    for (pos, paradigm_id), actual in sorted(agreement_signatures.items()):
        missing = sorted(AGREEMENT_SIGNATURES - actual, key=repr)
        if missing:
            errors.append(f"paradigm {paradigm_id!r}: missing signatures for {pos} agreement {missing!r}")
    if analyses == 0:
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
