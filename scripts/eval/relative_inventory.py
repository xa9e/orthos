#!/usr/bin/env python3
"""Where would a nearest-head matcher lose a Russian relative?

Usage: python3 scripts/eval/relative_inventory.py --gsd-train ru_gsd-ud-train.conllu
Source: https://raw.githubusercontent.com/UniversalDependencies/UD_Russian-GSD/r2.19/ru_gsd-ud-train.conllu
Russian GSD (McDonald, Nikolaev, Lyashevskaya), CC BY-SA 4.0.
https://universaldependencies.org/treebanks/ru_gsd/index.html
See https://universaldependencies.org/ru/dep/acl-relcl.html for the attachment convention.

Development split only. Counts are structural opportunities, *not* a score.
An acl:relcl head need not be a finite verb. The six-token window counts
UD tokens, not Orthos tokenizer output. No sentence text is exported.
"""

import argparse
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path

TRAIN_SHA = "f434e52cdc24a154df0de850b86ea0fc829d51f11d33211fa09753d3e3a35584"


def inventory(path):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != TRAIN_SHA:
        raise ValueError("Expected UD Russian GSD r2.19 train, not a test or dev split")
    totals = Counter()
    roles = defaultdict(Counter)
    for block in data.decode("utf-8").strip().split("\n\n"):
        rows = {int(r[0]): r for r in (line.split("\t") for line in block.splitlines())
                if r[0].isdigit()}
        totals["sentences"] += 1
        found = False
        for i, pronoun in rows.items():
            if pronoun[2] != "который":
                continue
            totals["relative_lemma_tokens"] += 1
            predicate = int(pronoun[6])
            while predicate and rows[predicate][7] != "acl:relcl":
                predicate = int(rows[predicate][6])
            if not predicate:
                continue
            found = True
            totals["inside_relative"] += 1
            role = pronoun[7]
            if int(pronoun[6]) != predicate or role not in (
                    "nsubj", "nsubj:pass", "obj", "iobj", "obl"):
                continue
            counts = roles[role.split(":")[0]]  # include nsubj:pass with nsubj
            counts["direct"] += 1
            counts["predicate_in_next_six"] += 0 < predicate - i <= 6
            end = next((k for k in range(predicate + 1, len(rows) + 1)
                        if rows[k][3] == "PUNCT"), len(rows) + 1)
            counts["material_after_predicate"] += end > predicate + 1
            counts["over_six_after_predicate"] += end > predicate + 7
            # [noun] , [optional preposition] [relative]
            head = int(rows[predicate][6])
            prev = rows.get(i - 1)
            prep = prev and prev[7] == "case" and int(prev[6]) == i
            comma = i - (2 if prep else 1)
            if comma != head + 1 or rows[comma][1] != ",":
                continue
            counts["adjacent_head"] += 1
            for k in range(head - 1, max(0, head - 7), -1):
                if rows[k][3] == "PUNCT":
                    break
                if rows[k][3] in ("NOUN", "PROPN"):
                    counts["adjacent_head_with_prior_noun"] += 1
                    break
        totals["sentences_with_relative"] += found
    return {"sha256": TRAIN_SHA, "counts": totals, "roles": roles}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--gsd-train", required=True, type=Path)
    print(json.dumps(inventory(cli.parse_args().gsd_train), indent=2, sort_keys=True))
