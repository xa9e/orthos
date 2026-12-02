#!/usr/bin/env python3
"""Validate reviewed full adjective paradigms in the bootstrap dictionary.

The inventory is explicit, rather than an extrapolation from lemma suffixes.
Do not silently accept additional spellings or lose case/animacy readings.
"""
from __future__ import annotations

import argparse
from collections import Counter
from pathlib import Path

CASES = ("nom", "gen", "dat", "acc", "ins", "prep")


def expected_rows(inventory: Path) -> tuple[set[str], Counter]:
    lemmas: set[str] = set()
    rows: Counter = Counter()
    for line_no, line in enumerate(inventory.read_text(encoding="utf-8").splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        columns = line.split("\t")
        if len(columns) != 14 or not all(word.isalpha() for word in columns):
            raise ValueError(f"{inventory}:{line_no}: expected 14 alphabetic columns")
        lemma, mg, md, mi, mp, fn, fo, fa, fi, nn, pn, pg, pd, pi = columns
        if lemma in lemmas:
            raise ValueError(f"{inventory}:{line_no}: duplicate lemma {lemma!r}")
        lemmas.add(lemma)

        def add(form: str, gender: str, number: str, case: str, animacy: str = "") -> None:
            features = {"number": number, "case": case, "adj_form": "full", "degree": "pos"}
            if gender:
                features["gender"] = gender
            if animacy:
                features["animacy"] = animacy
            rows[(form, lemma, "ADJ", tuple(sorted(features.items())))] += 1

        for gender, number, forms in (
            ("masc", "sing", (lemma, mg, md, lemma, mi, mp)),
            ("fem", "sing", (fn, fo, fo, fa, fo, fo)),
            ("neut", "sing", (nn, mg, md, nn, mi, mp)),
            ("", "plur", (pn, pg, pd, pn, pi, pg)),
        ):
            for case, form in zip(CASES, forms, strict=True):
                if case == "acc" and (gender == "masc" or number == "plur"):
                    add(form, gender, number, case, "inan")
                    add(mg if gender == "masc" else pg, gender, number, case, "anim")
                else:
                    add(form, gender, number, case)
        add(fi, "fem", "sing", "ins")
    if not lemmas or any(count != 1 for count in rows.values()):
        raise ValueError(f"{inventory}: empty or duplicate paradigm readings")
    return lemmas, rows


def validate(demo: Path, inventory: Path) -> list[str]:
    try:
        lemmas, expected = expected_rows(inventory)
        actual: Counter = Counter()
        errors: list[str] = []
        for line_no, line in enumerate(demo.read_text(encoding="utf-8").splitlines(), 1):
            if not line or line.startswith("#"):
                continue
            columns = line.split("\t")
            if len(columns) != 4 or not all(columns):
                errors.append(f"{demo}:{line_no}: expected four nonempty TSV columns")
                continue
            form, lemma, pos, raw_features = columns
            if lemma not in lemmas or pos not in {"ADJ", "ADJF"}:
                continue
            tags = raw_features.split("|")
            if "adj_form=short" in tags:
                continue
            pairs = [tag.split("=", 1) for tag in tags]
            if any(len(pair) != 2 or not all(pair) for pair in pairs):
                errors.append(f"{demo}:{line_no}: invalid adjective feature")
                continue
            features = dict(pairs)
            if len(features) != len(pairs):
                errors.append(f"{demo}:{line_no}: duplicate adjective feature")
                continue
            actual[(form, lemma, pos, tuple(sorted(features.items())))] += 1
        errors.extend(f"missing reviewed reading: {key!r} (count {count})"
                      for key, count in sorted((expected - actual).items()))
        errors.extend(f"unexpected reviewed reading: {key!r} (count {count})"
                      for key, count in sorted((actual - expected).items()))
        return errors
    except (OSError, UnicodeError, ValueError) as exc:
        return [str(exc)]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--demo", type=Path, default=Path("data/lexicon/demo_morph.tsv"))
    parser.add_argument("--inventory", type=Path, default=Path("testdata/fixtures/morph/demo_adjective_paradigms.tsv"))
    args = parser.parse_args()
    errors = validate(args.demo, args.inventory)
    for error in errors:
        print(error)
    if not errors:
        lemmas, rows = expected_rows(args.inventory)
        print(f"ok: {len(lemmas)} reviewed paradigms, {len(rows)} exact readings")
    return int(bool(errors))


if __name__ == "__main__":
    raise SystemExit(main())
