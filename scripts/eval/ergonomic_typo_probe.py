#!/usr/bin/env python3
"""Test Ergokeygen's word comfort as a spelling tiebreaker. Never runs its generator."""
from __future__ import annotations

import argparse
import json
import re
import subprocess
from collections import Counter
from functools import lru_cache
from pathlib import Path

if __package__:
    from .benchmark_indexed_lookup import contains, full_index
    from .keyboard_sample import NEAR, checked_phrases, generated
else:
    from benchmark_indexed_lookup import contains, full_index
    from keyboard_sample import NEAR, checked_phrases, generated


# Translate printed Cyrillic labels to the same physical keys in ANSI QWERTY.
# No phone layouts, motor trace, timing from the typist, or assumption about ё.
KEYS = str.maketrans("йцукенгшщзхъфывапролджэячсмитьбю", "qwertyuiop[]asdfghjkl;'zxcvbnm,.")


def tie(typed, known):
    if any(c not in NEAR for c in typed):
        return None
    candidates = [(i, tier, typed[:i] + c + typed[i + 1:])
                  for i, ch in enumerate(typed) for tier in ("direct", "diag")
                  for c in NEAR[ch][tier] if known(typed[:i] + c + typed[i + 1:])]
    if len(candidates) == 2 and candidates[0][:2] == candidates[1][:2]:
        return tuple(sorted(c for _, _, c in candidates))
    return None


def measure(rows, known, score):
    result = Counter()
    examples = []
    for typed, expected in rows:
        pair = tie(typed, known)
        if pair is None or expected not in pair:
            continue
        result["pairs"] += 1
        values = [score(w) for w in pair]
        if None in values:
            result["unsupported_keys"] += 1
            continue
        if values[0] == values[1]:
            result["comfort_tie"] += 1
            continue
        chosen = pair[values.index(min(values))]
        result["comfort_exact" if chosen == expected else "comfort_wrong"] += 1
        # Also test a local surrogate: under the same typed prefix, take the
        # intended key requiring the least ergonomic effort. Shared prefix
        # costs cancel; no unrelated suffix affects the result.
        pos = next(i for i, (left, right) in enumerate(zip(*pair)) if left != right)
        prefix_values = [score(w[:pos + 1]) for w in pair]
        if None in prefix_values:
            result["prefix_unsupported"] += 1
        elif prefix_values[0] == prefix_values[1]:
            result["prefix_tie"] += 1
        else:
            local = pair[prefix_values.index(min(prefix_values))]
            result["prefix_exact" if local == expected else "prefix_wrong"] += 1
        if len(examples) < 12:
            examples.append(dict(typed=typed, expected=expected, effective=dict(zip(pair, values)), chosen=chosen))
    return {"counts": result, "examples": examples}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--ergokeygen", required=True, type=Path)
    cli.add_argument("--morph-lexicon", required=True, type=Path)
    cli.add_argument("--sample-per-band", type=int, default=512)
    cli.add_argument("--mode", choices=("alternate", "onehand"), default="alternate")
    args = cli.parse_args()
    with Path(str(args.morph_lexicon) + ".idx").open("rb") as index:
        buckets, count = full_index(index, args.morph_lexicon)

        def known(word):
            return contains(index, word.encode("utf-8"), buckets)

        @lru_cache(maxsize=1024)
        def score(word):
            keys = word.translate(KEYS)
            if keys == word or any(ord(c) > 127 for c in keys):
                return None
            r = subprocess.run([str(args.ergokeygen.resolve()), "score", keys, "--mode", args.mode],
                               text=True, capture_output=True, check=False, timeout=4)
            m = re.search(r"^total:\s*([+-]?\d+\.\d+)$", r.stdout, re.MULTILINE)
            return float(m.group(1)) if r.returncode == 0 and m else None

        manual = [(r.target.lower(), r.replacement.lower()) for r in checked_phrases()
                  if r.replacement != "-" and " " not in r.replacement]
        synth = [(r.target, r.replacement) for r in generated(args.morph_lexicon, args.sample_per_band)
                 if r.group.startswith("near_") and r.replacement != "-"]
        paired = [("пишкт", "пишет"), ("пишкт", "пишут"),
                  ("наьираемого", "набираемого"), ("наьираемого", "натираемого")]
        out = dict(mode=args.mode, index_keys=count, synthetic_pool=len(synth),
                   same_observed_different_intent=measure(paired, known, score),
                   manual=measure(manual, known, score), synthetic=measure(synth, known, score))
    print(json.dumps(out, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
