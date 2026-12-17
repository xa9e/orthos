"""Deterministic Russian keyboard challenge; no generator data comes from Orthos rules."""

from __future__ import annotations

import csv
import hashlib
import re
from collections import Counter
from itertools import product
from pathlib import Path

if __package__:
    from .benchmark_indexed_lookup import BUCKET, HEADER, contains, full_index, read_record
    from .production_ne import Case
else:
    from benchmark_indexed_lookup import BUCKET, HEADER, contains, full_index, read_record
    from production_ne import Case


FIXTURE = Path(__file__).resolve().parents[2] / "testdata/fixtures/eval/keyboard_chat.tsv"
PHRASES = {"short", "ending", "direct", "diag", "particle"}
ROWS = ("йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю")
# Quarter-key coordinates, independent of the production neighbor table.
KEYS = {ch: (r, 4 * j + delta) for r, (row, delta) in enumerate(zip(ROWS, (0, 1, 3)))
        for j, ch in enumerate(row)}


def distance(a, b):
    ra, xa = KEYS[a]
    rb, xb = KEYS[b]
    if ra == rb and abs(xa - xb) == 4:
        return "direct"
    if abs(ra - rb) == 1 and abs(xa - xb) <= 3:
        return "diag"
    return "far"


NEAR = {ch: {d: [c for c in KEYS if ch != c and distance(ch, c) == d]
             for d in ("direct", "diag", "far")} for ch in KEYS}


def checked_phrases():
    with FIXTURE.open(encoding="utf-8", newline="") as src:
        rows = [Case(**row) for row in csv.DictReader(src, delimiter="\t")]
    for c in rows:
        if c.group not in PHRASES:
            if c.target != "-" or c.replacement != "-":
                raise ValueError(f"{c.id}: bad control")
            continue
        joined = c.replacement.replace(" ", "").lower()
        if c.text.count(c.target) != 1 or len(joined) != len(c.target):
            raise ValueError(f"{c.id}: check spelling target")
        [(i, a, b)] = [(i, a, b) for i, (a, b) in enumerate(zip(c.target.lower(), joined))
                       if a != b]
        kind = distance(a, b)
        group = ("particle" if " " in c.replacement else "ending" if i >= len(joined) - 2
                 else "short" if len(joined) < 7 else kind)
        if kind == "far" or group != c.group:
            raise ValueError(f"{c.id}: wrong keyboard group")
    if len({c.id for c in rows}) != len(rows):
        raise ValueError("duplicate IDs")
    return rows


def chat_cases(cache):
    rows = checked_phrases()
    positive = [c for c in rows if c.group in PHRASES]
    with Path(str(cache) + ".idx").open("rb") as idx:
        buckets, _ = full_index(idx, cache)

        def known(word):
            return contains(idx, word.lower().replace("ё", "е").encode(), buckets)

        for c in positive:
            if known(c.target) or not all(known(w) for w in c.replacement.split()):
                raise ValueError(f"{c.id}: expected OOV input and known replacement")
        for c in rows:
            if c.group == "ambiguous":
                neighbors = {c.text[:i] + alt + c.text[i + 1:]
                             for i, ch in enumerate(c.text) for alt in NEAR[ch]["direct"]}
                if known(c.text) or sum(map(known, neighbors)) < 2:
                    raise ValueError(f"{c.id}: expected at least two dictionary neighbors")
    rows.extend(Case("ok-" + c.id, "paired", c.text.replace(c.target, c.replacement))
                for c in positive)
    for i, form in enumerate(("@{}", "#{}", "`{}`", "{}.txt", "https://example.org/{}",
                              "{}_id", "слово «{}»")):
        rows.extend(Case(f"lit{i}-" + c.id, "protected", form.format(c.target)) for c in positive)
    return rows


def generated(cache, size):
    """Take size independent sources in each of six bands; never persist dictionary rows."""
    bands = list(product(("short", "normal", "long"), ("stem", "end")))
    queue = Counter({f"{a}_{b}": size for a, b in bands})
    rows, used = [], set()

    def append(group, word, replacement="-"):
        target = "-" if replacement == "-" else word
        rows.append(Case(f"sim-{len(rows)}", group, word, target, replacement))

    with Path(str(cache) + ".idx").open("rb") as idx, Path(str(cache) + ".idx").open("rb") as stream:
        buckets, _ = full_index(idx, cache)

        def known(word):
            return contains(idx, word.encode(), buckets)

        # Away from the head of the index used by the doubled-letter benchmark.
        start = 41_179
        stream.seek(HEADER.size + BUCKET.size * start)
        offset, count = BUCKET.unpack(stream.read(BUCKET.size))
        if not count:
            raise ValueError("unexpected empty start bucket")
        stream.seek(offset)
        while sum(queue.values()):
            word = read_record(stream).decode()
            if not re.fullmatch("[а-я]{5,20}", word):
                continue
            n = len(word)
            band = "short" if n < 7 else "normal" if n <= 12 else "long"
            seed = hashlib.sha256(("keyboard/v1/" + word).encode()).digest()
            zone = "end" if seed[0] & 1 else "stem"
            group = band + "_" + zone
            if not queue[group]:
                continue
            pos = n - 2 + seed[1] % 2 if zone == "end" else seed[1] % (n - 2)
            direction = "diag" if seed[2] & 1 else "direct"

            def change(kind):
                choices = NEAR[word[pos]][kind]
                return word[:pos] + choices[seed[3] % len(choices)] + word[pos + 1:]

            typo = change(direction)
            if known(typo):
                append("real_neighbor", typo)
                continue
            if typo in used:
                continue
            used.add(typo)
            append("near_" + group, typo, word)
            queue[group] -= 1
            append("dictionary", word)
            prefix = word[:-(1 + seed[4] % 3)]
            if len(prefix) >= 5 and not known(prefix):
                append("cut", prefix)
            # Three contrast transformations plus accidental insertion beside a key.
            source = min(pos, n - 2)
            a, b = word[source:source + 2]
            tag, other = (
                ("far", change("far")),
                ("loss", word[:pos] + word[pos + 1:]),
                ("swap", word[:source] + b + a + word[source + 2:]),
                ("adjacent_extra", word[:pos] + typo[pos] + word[pos:]),
            )[seed[5] % 4]
            if not known(other):
                append(tag, other, word)
    return rows
