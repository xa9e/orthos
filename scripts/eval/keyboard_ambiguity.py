#!/usr/bin/env python3
"""Offline neighbourhood audit, not a spell-checker or accuracy estimate.

Enumerate all single-letter edits of a Russian word against the production
RLI3 surface index. No project overlay, POS filter, ranking or auto-fix. RLI3
keys fold ё to е; this probe therefore accepts only lower-case а..я and
does not infer ё. The product has stricter edit budgets and safeguards.
"""
from __future__ import annotations

import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path

if __package__:
    from .benchmark_indexed_lookup import contains, full_index
    from .production_p2 import P2, load_cases
else:
    from benchmark_indexed_lookup import contains, full_index
    from production_p2 import P2, load_cases


# Independent geometric oracle; coordinates in quarter-key widths.
ROWS = ("йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю")
KEYS = {c: (y, 4 * x + (0, 1, 3)[y]) for y, row in enumerate(ROWS) for x, c in enumerate(row)}
EXAMPLES = ("клавратура", "програима", "наьираемого", "нкжно", "предагать", "поищт",
            "алгоритьм", "докумнеты", "проверка")


def channel(a, b):
    row, x = KEYS[a]
    other, y = KEYS[b]
    if row == other and abs(x - y) == 4:
        return "direct"
    if abs(row - other) == 1 and abs(x - y) < 4:
        return "diagonal"
    return "other"


def inventory(word, known):
    if not 1 <= len(word) <= 32 or any(c not in KEYS for c in word):
        raise ValueError("expected 1..32 lowercase letters а..я; use е for ё")
    found = defaultdict(set)

    def add(kind, candidate):
        if candidate != word and known(candidate):
            found[kind].add(candidate)

    for i, char in enumerate(word):
        left, right = word[:i], word[i + 1:]
        add("extra", left + right)
        if right:
            add("swap", left + right[0] + char + right[1:])
        for c in KEYS:
            add(channel(char, c), left + c + right)
            add("missing", left + c + word[i:])
    for c in KEYS:
        add("missing", word + c)
    return {key: sorted(forms) for key, forms in sorted(found.items())}


def inject(word):
    """One deterministic mid-word edit per type. Not independent samples."""
    i = len(word) // 2
    left, c, right = word[:i], word[i], word[i + 1:]
    direct = next(x for x in KEYS if channel(c, x) == "direct")
    diagonal = next(x for x in KEYS if channel(c, x) == "diagonal")
    yield "direct", left + direct + right
    yield "diagonal", left + diagonal + right
    yield "extra_neighbour", left + c + direct + right
    yield "missing", left + right
    if c != right[0]:
        yield "swap", left + right[0] + c + right[1:]


def audit(known):
    # Do not use any of the original typo labels as inputs.
    words = sorted({c.replacement.lower().replace("ё", "е") for c in load_cases()
                    if c.group in P2 - {"boundary"}})
    counts = defaultdict(Counter)
    for word in words:
        if len(word) < 4 or not known(word):
            raise ValueError(f"invalid clean fixture: {word}")
        for op, noisy in inject(word):
            if known(noisy):
                counts[op]["already_known"] += 1
                continue
            hits = inventory(noisy, known)
            values = set().union(*hits.values())
            if word not in values:
                raise ValueError(f"missing reverse operation: {op}")
            counts[op]["one_surface" if len(values) == 1 else "multiple_surfaces"] += 1
            near = set(hits.get("direct", []) + hits.get("diagonal", []))
            if len(near) == 1 and word not in near:
                counts[op]["unique_but_wrong_neighbour"] += 1
    return {"base_forms": len(words), "counts": counts}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("cache", type=Path, help="full OpenCorpora .bincache")
    cli.add_argument("words", nargs="*", default=EXAMPLES)
    cli.add_argument("--audit", action="store_true", help="also probe P2 reference words")
    args = cli.parse_args()
    with Path(str(args.cache) + ".idx").open("rb") as index:
        buckets, entries = full_index(index, args.cache)

        def known(word):
            return contains(index, word.encode(), buckets)

        examples = {w: {"known": known(w), "edits": inventory(w, known)} for w in args.words}
        out = {"RLI3_entries": entries, "examples": examples}
        if args.audit:
            out["synthetic"] = audit(known)
    print(json.dumps(out, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
