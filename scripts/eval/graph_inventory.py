#!/usr/bin/env python3
"""Enumerate three OC ending collisions independently of the chat engine.

Only 5–6-letter Cyrillic surfaces and the families кт (к → е/у before т),
еи and ии (и → м/т) are probed. All labels use ё-folded RLI3 keys. These
are synthetic counterfactuals, not natural samples or a full Russian benchmark.
Never print the dictionary records or include them in the source tree.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
from collections import Counter
from pathlib import Path

if __package__:
    from . import production_graph as graph
    from .benchmark_indexed_lookup import BUCKET, HEADER, full_index, read_record
else:
    import production_graph as graph
    from benchmark_indexed_lookup import BUCKET, HEADER, full_index, read_record

# Third-person singular, plural alternative, observed typo suffix, plural subject.
FAMILIES = (("ет", "ут", "кт", "они"), ("ет", "ем", "еи", "мы"), ("ит", "им", "ии", "мы"))


def vocabulary(cache):
    # 4–7 covers all possible one-letter neighbours of our 5–6-letter sources.
    with Path(str(cache) + ".idx").open("rb") as index:
        buckets, entries = full_index(index, cache)
        index.seek(HEADER.size + BUCKET.size * buckets)
        for _ in range(entries):
            key = read_record(index)
            if 8 <= len(key) <= 14 and re.fullmatch("[а-я]{4,7}", word := key.decode()):
                yield word


def domains(words):
    for singular in sorted(words):
        if len(singular) not in (5, 6):
            continue
        for ending, other, typo, subject in FAMILIES:
            if singular.endswith(ending):
                source, plural = (singular[:-2] + s for s in (typo, other))
                if plural in words and source not in words:
                    yield source, singular, plural, subject


def same_verb(forms, singular, plural, subject):
    """Require a unique lemma and unambiguous signatures in *all* readings."""
    lemmas = set()
    for word, person, number in ((singular, "Third", "Singular"),
                                 (plural, "First" if subject == "мы" else "Third", "Plural")):
        if not forms[word]:
            return False
        for reading in forms[word]:
            f = reading["features"]
            if (reading["pos"] != "Verb" or f["mood"] != "Indicative"
                    or f["tense"] not in {"Present", "Future"}
                    or (f["person"], f["number"]) != (person, number)):
                return False
            lemmas.add(reading["lemma_id"])
    return None not in lemmas and len(lemmas) == 1


def challenge(cache, binary):
    words = set(vocabulary(cache))
    pairs = list(domains(words))
    needed = sorted({word for _, a, b, _ in pairs for word in (a, b)})
    forms = {}
    for i in range(0, len(needed), 96):
        forms.update(graph.read_forms(binary, cache, set(needed[i:i + 96])))
    frozen = {c.target for c in graph.load_cases() if c.group in graph.FLIPS}
    stats = Counter(raw=len(pairs))
    cases = []
    for source, a, b, subject in pairs:
        if not same_verb(forms, a, b, subject):
            continue
        stats["same_finite_verb"] += 1
        if source in frozen:
            stats["excluded_manual"] += 1
            continue
        edits = graph.inventory(source, words.__contains__)
        group = ("crowded" if len(edits["direct"]) > 2
                 else "other_edit" if len(edits) > 1 else "only_two")
        stats[group] += 1
        for pronoun, answer in (("он", a), (subject, b)):
            cases.append(graph.p2.Case(str(len(cases)), group, pronoun + " " + source,
                                      source, answer))
            cases.append(graph.p2.Case(str(len(cases)), "known", pronoun + " " + answer))
        cases.append(graph.p2.Case(str(len(cases)), "bare", source))
        cases.append(graph.p2.Case(str(len(cases)), "unsupported", "вы " + source))
    if not cases or stats["excluded_manual"] != len(frozen):
        raise ValueError("incomplete inventory or changed manual overlap")
    return cases, stats


def summarize(cases, output):
    rows = graph.p2.decode_issues(cases, output)
    groups = {}
    hits, predictions = Counter(), {}
    for case in cases:
        issues = rows[case.id]
        result = graph.outcome(case, issues)
        if result == "exact":
            hits[case.group, case.target] += 1
        # Do not attribute a pre-existing, independent rule to the new channel.
        kinds = [((i.get("proof") or {}).get("conflict") or {}).get("kind") for i in issues]
        if kinds == ["duplicated_letter_in_unknown_word"]:
            result = "collapsed_duplicate"
        groups.setdefault(case.group, Counter()).update(["total", result])
        predictions[case.id] = (result, [(i["rule_id"], i["span"], i.get("replacement"), k)
                                         for i, k in zip(issues, kinds)])
    paired = Counter(group for (group, _), count in hits.items() if count == 2)
    return {"queries": groups, "pairs_with_both_correct": paired, "predictions": predictions}


def compact(cases, report):
    """Compare case identities, not just totals. Never serialize input words."""
    old, new = report["baseline"]["chat"], report["candidate"]["chat"]
    before, after = old.pop("predictions"), new.pop("predictions")
    report["changed_predictions"] = Counter(after[k][0] for k in after if after[k] != before[k])
    if "auto" not in old:
        return
    old_auto, new_auto = (r.pop("auto")["applied"] for r in (old, new))
    report["changed_bulk_results"] = sum(old_auto.get(k) != new_auto.get(k)
                                         for k in old_auto.keys() | new_auto.keys())
    for r, edits, predictions in ((old, old_auto, before), (new, new_auto, after)):
        r["bulk_by_group"] = Counter(c.group for c in cases if c.id in edits)
        r["bulk_from_duplicate"] = sum(predictions[k][0] == "collapsed_duplicate" for k in edits)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", type=Path, required=True)
    cli.add_argument("--baseline", type=Path, required=True,
                     help="frozen binary for OC readings and baseline predictions")
    cli.add_argument("--morph-lexicon", type=Path, required=True)
    cli.add_argument("--with-supplement", action="store_true")
    cli.add_argument("--audit-fixes", action="store_true", help="also preview each via fix-tree")
    args = cli.parse_args()
    args.without_maps = args.variants = False
    cases, counts = challenge(args.morph_lexicon, args.baseline)
    digest = hashlib.sha256("\n".join(f"{c.group}\t{c.text}\t{c.replacement}" for c in cases)
                            .encode()).hexdigest()
    report = {"source_sha256": digest, "typo_pairs": counts}
    for name, binary in (("baseline", args.baseline), ("candidate", args.orthos)):
        report[name] = graph.p2.run(binary, args, cases, scorer=summarize)
        report[name]["sha256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    compact(cases, report)
    print(json.dumps(report, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
