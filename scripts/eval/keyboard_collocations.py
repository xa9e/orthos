#!/usr/bin/env python3
"""Offline evidence probe, NOT a checker or a model to ship.

Given two agreeing passive participles and their noun, compare ordered
lemma bigrams to a common patient role. Only pinned UD Russian training
files are read. Never resolve the KEEP/edit decision here.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from itertools import product
from pathlib import Path

if __package__:
    from .keyboard_ambiguity import contains, full_index, inventory
    from .keyboard_constraints import MODIFIER, NOUNS, read_forms
else:
    from keyboard_ambiguity import contains, full_index, inventory
    from keyboard_constraints import MODIFIER, NOUNS, read_forms


# UD r2.19; attribution and manual download in docs/keyboard-collocations.ru.md.
TRAIN = {
    "ru_gsd-ud-train.conllu": "f434e52cdc24a154df0de850b86ea0fc829d51f11d33211fa09753d3e3a35584",
    "ru_taiga-ud-train-a.conllu": "48205ec38c2d6c530415dc27f1277e37db296b8ed37b0acfbed7586ce7d0351f",
    "ru_taiga-ud-train-b.conllu": "e207b0518bbcb12f6325e99a726a5a46c2c98876c2dc4b0f0cf8d72791e06078",
    "ru_taiga-ud-train-c.conllu": "3858143d8b5330cca78c1a73031f89cb8e6b9181d521c60d36195f9eee113146",
    "ru_taiga-ud-train-d.conllu": "24f520ec5e374ff8ef5660ba83c37ee658c35e953c83a825f296225e88bb04a7",
    "ru_taiga-ud-train-e.conllu": "56f197a7c36f481ade530001d035e498819a628923d2b4a1f594aab274ccb311",
}
CAP = 255
MIN_SUPPORT = 3
MIN_RATIO = 4


def paired_lemmas(participles, nouns):
    """Never combine tags from different OC readings, e.g. for 'сыра'."""
    pairs = {
        (p["lemma"], n["lemma"]) for p, n in product(participles, nouns)
        if p["pos"] == "Participle" and p["features"]["voice"] == "Passive"
        and n["pos"] == "Noun"
        and all(p["features"][k] and p["features"][k] == n["features"][k]
                for k in ("gender", "number", "case"))
    }
    if len(pairs) != 1:
        raise ValueError(f"expected one supported lemma pair, got {pairs}")
    return pairs.pop()


def queries(binary, cache):
    with Path(f"{cache}.idx").open("rb") as index:
        buckets, _ = full_index(index, cache)

        def known(word):
            return contains(index, word.encode(), buckets)

        direct = inventory(MODIFIER, known).get("direct", [])
        if known(MODIFIER) or len(direct) != 2:
            raise ValueError("expected a nonword with two keyboard neighbours")
    # Controls are stipulated, not claimed to be keyboard neighbours. No gold
    # preferences enter either the measurement or the decision function.
    groups = [
        (MODIFIER, direct, (*NOUNS, "номера", "картофеля")),
        ("control", ("принимаемого", "занимаемого"), ("решения", "места", "участия", "положения")),
    ]
    words = {word for _, options, heads in groups for word in (*options, *heads)}
    forms = read_forms(binary, cache, words)
    return {
        f"{source} {noun}": {w: paired_lemmas(forms[w], forms[noun]) for w in options}
        for source, options, heads in groups for noun in heads
    }


def sentences(lines):
    """Basic CoNLL-U tree: skip multi-word token ranges and empty nodes."""
    rows = {}
    for line in lines:
        if not line.strip():
            if rows:
                yield rows
                rows = {}
        elif not line.startswith("#"):
            fields = line.rstrip("\r\n").split("\t")
            if len(fields) != 10:
                raise ValueError("expected 10 CoNLL-U columns")
            if fields[0].isdigit():
                rows[int(fields[0])] = fields
    if rows:
        yield rows


def observations(rows, wanted):
    """Only verb→noun bigrams and basic edges with an explicit patient role."""
    for i, row in rows.items():
        if row[3] != "NOUN":
            continue
        noun = row[2].casefold()
        prev = rows.get(i - 1)
        if prev and prev[3] == "VERB":
            key = prev[2].casefold(), noun
            if key in wanted:
                yield "bigram", key
        head = rows.get(int(row[6]))
        if head and head[3] == "VERB" and row[7] in ("obj", "nsubj:pass"):
            key = head[2].casefold(), noun
            if key in wanted:
                yield "patient", key
    for row in rows.values():
        if row[3] != "VERB" or row[7] != "acl":
            continue
        features = row[5].split("|")
        if "VerbForm=Part" in features and "Voice=Pass" in features:
            noun = rows.get(int(row[6]))
            if noun and noun[3] == "NOUN":
                key = row[2].casefold(), noun[2].casefold()
                if key in wanted:
                    yield "patient", key


def count(directory, wanted):
    # Only the requested pairs, capped; identical sentence forms vote once,
    # even when repeated across shards. Never persist texts or fingerprints.
    hits = {kind: {key: set() for key in wanted} for kind in ("bigram", "patient")}
    totals = {}
    for name, expected in TRAIN.items():
        path = directory / name
        with path.open("rb") as stream:
            digest = hashlib.sha256()
            for chunk in iter(lambda: stream.read(1 << 20), b""):
                digest.update(chunk)
            if digest.hexdigest() != expected:
                raise ValueError(f"wrong SHA256 for {name}; expected UD r2.19 train")
            stream.seek(0)
            tokens = n = 0
            for rows in sentences(line.decode() for line in stream):
                tokens += len(rows)
                n += 1
                matches = set(observations(rows, wanted))
                if matches:
                    forms = "\t".join(row[1].casefold() for row in rows.values())
                    fingerprint = hashlib.sha256(forms.encode()).digest()
                    for kind, key in matches:
                        if len(hits[kind][key]) < CAP:
                            hits[kind][key].add(fingerprint)
        totals[name] = {"sentences": n, "syntactic_words": tokens}
    return totals, hits


def preference(votes):
    """Positive signal for ordering only. KEEP and both options survive."""
    if len(votes) != 2:
        raise ValueError("expected exactly two manual choices")
    best, other = sorted(votes, key=votes.get, reverse=True)
    if votes[best] >= MIN_SUPPORT and votes[best] + 1 >= MIN_RATIO * (votes[other] + 1):
        return best
    return None


def probe(binary, cache, directory):
    trials = queries(binary, cache)
    keys = {key for choices in trials.values() for key in choices.values()}
    totals, hits = count(directory, keys)
    report = {}
    for trial, choices in trials.items():
        signals = {}
        for kind in hits:
            votes = {word: len(hits[kind][pair]) for word, pair in choices.items()}
            signals[kind] = {"votes": votes, "preferred": preference(votes)}
        report[trial] = {"lemma_pairs": choices, "keep": True, **signals}
    return {"train": totals, "cap": CAP, "min_support": MIN_SUPPORT,
            "min_smoothed_ratio": MIN_RATIO, "trials": report}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", required=True)
    cli.add_argument("--morph-lexicon", required=True, type=Path)
    cli.add_argument("--ud-dir", required=True, type=Path)
    args = cli.parse_args()
    print(json.dumps(probe(args.orthos, args.morph_lexicon, args.ud_dir),
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
