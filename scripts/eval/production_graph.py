#!/usr/bin/env python3
"""Pronoun counterfactuals on full OpenCorpora, through chat check-jsonl and fix-tree.

The two members of each pair differ only in the pronoun. This is a deliberately
constructed regression test, not a sample of the error rate in natural Russian.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path

if __package__:
    from . import production_p2 as p2
    from .benchmark_indexed_lookup import contains, full_index, measure
    from .keyboard_ambiguity import inventory
    from .keyboard_constraints import read_forms, support
else:
    import production_p2 as p2
    from benchmark_indexed_lookup import contains, full_index, measure
    from keyboard_ambiguity import inventory
    from keyboard_constraints import read_forms, support

FIXTURE = p2.FIXTURE.with_name("graph_agreement.tsv")
FLIPS = {"number", "person"}
CONTROLS = {"scope", "literal", "collision", "known"}
SUCCESS = {"exact", "both", "quiet"}


def load_cases():
    with FIXTURE.open(encoding="utf-8", newline="") as src:
        cases = [p2.Case(**dict(r, text=r["text"].replace("\\n", "\n").replace("\\r", "\r")))
                 for r in csv.DictReader(src, delimiter="\t")]
    pairs = defaultdict(list)
    extra = []
    for case in cases:
        if case.group in CONTROLS:
            if (case.target, case.replacement) != ("-", "-"):
                raise ValueError(f"{case.id}: malformed control")
            continue
        if case.group not in FLIPS | {"choices"} or case.text.count(case.target) != 1:
            raise ValueError(f"{case.id}: invalid group or target")
        if case.group == "choices":
            if len(set(case.replacement.split("|"))) != 2:
                raise ValueError(f"{case.id}: expected two options")
            continue
        pairs[case.target].append(case)
        extra.append(p2.Case("ok-" + case.id, "corrected",
                             case.text.replace(case.target, case.replacement)))
    for word, pair in pairs.items():
        first, second = pair
        if (first.group != second.group or first.replacement == second.replacement
                or first.text.split(" ", 1)[1] != second.text.split(" ", 1)[1]):
            raise ValueError(f"{word}: change only the controller")
        extra.append(p2.Case("bare-" + first.id, "bare", word))
        for a, b in (pair, pair[::-1]):
            # One document, same source surface. A cached final answer is wrong.
            extra.append(p2.Case("again-" + a.id, "repeated", a.text + ". " + b.text,
                                 word, a.replacement + "|" + b.replacement))
        for i, answers in enumerate(((first.replacement, "-"), ("-", first.replacement))):
            text = ". ".join(("ты " + word) if x == "-" else first.text for x in answers)
            extra.append(p2.Case(f"mixed{i}-" + first.id, "mixed", text, word, "|".join(answers)))
    cases.extend(extra)
    if not pairs or len({c.id for c in cases}) != len(cases):
        raise ValueError("duplicate IDs or empty graph challenge")
    return cases


def verify_domains(cases, binary, cache):
    """Use a separate RLI3 edit enumerator and isolated readings, not detector decisions."""
    labels = defaultdict(set)
    pronouns = set()
    for c in cases:
        if c.group in FLIPS:
            labels[c.target].add(c.replacement)
            pronouns.add(c.text.split()[0])
        elif c.group == "choices":
            labels[c.target].update(c.replacement.split("|"))
    with Path(str(cache) + ".idx").open("rb") as index:
        buckets, entries = full_index(index, cache)

        def known(w):
            return contains(index, w.encode(), buckets)

        for word, options in labels.items():
            direct = inventory(word, known).get("direct", [])
            if known(word) or len(options) != 2 or set(direct) != options:
                raise ValueError(f"{word}: expected OOV and exactly the two direct alternatives")
    forms = read_forms(binary, cache, pronouns.union(*labels.values()))
    for c in cases:
        if c.group in FLIPS:
            subject = c.text.split()[0]
            readings = [r for word in labels[c.target] for r in forms[word]]
            lemmas = {r.get("lemma_id") for r in readings}
            if (None in lemmas or len(lemmas) != 1
                    or any(r["pos"] != "Verb" or r["features"]["mood"] != "Indicative"
                           or r["features"]["tense"] not in ("Present", "Future")
                           for r in readings)):
                raise ValueError(f"{c.id}: ambiguous verb readings")
            keep = support(forms, subject, labels[c.target], "Pronoun", "Verb", ("person", "number"))
            if keep != [c.replacement]:
                raise ValueError(f"{c.id}: inconsistent pronoun agreement")
    return entries


def valid_review(issue, target, options, choices, prefix):
    proof = issue.get("proof") or {}
    conflict = proof.get("conflict") or {}
    if (proof.get("kind") != "lexical_conflict" or conflict.get("span") != issue["span"]
            or conflict.get("observed") != [target]
            or not any(f.get("key") == "edit_policy" and f.get("value") == "review_only"
                       for f in proof.get("facts", []))):
        return False
    expected = conflict.get("expected")
    if choices:
        return (issue.get("replacement") is None and issue.get("severity") == "info"
                and conflict.get("kind") == "keyboard_neighbor_choices"
                and isinstance(expected, list) and sorted(expected) == sorted(options))
    # The proof must belong to this occurrence, not just to the right spelling.
    subject = prefix.rstrip().split()[-1]
    start = prefix.rindex(subject)
    controller = {"start": start, "end": start + len(subject)}
    return (any(f.get("key") == "keyboard_controller" and f.get("span") == controller
                and f.get("value") == subject.decode() for f in proof["facts"])
            and conflict.get("kind") == "keyboard_neighbor_subject_agreement"
            and issue.get("replacement") == options[0] and expected == options)


def outcome(c, issues):
    text = c.text.encode()
    actual = [(p2.byte_span(c.id, text, i), i) for i in issues]
    if c.target == "-":
        return "unexpected" if actual else "quiet"
    if not actual:
        return "miss"
    choices = c.group == "choices"
    words = c.replacement.split("|")
    targets = [words] if choices else [[w] for w in words]
    if len(actual) != sum(opts != ["-"] for opts in targets):
        return "wrong_count"
    pos = 0
    for options in targets:
        start = text.index(c.target.encode(), pos)
        pos = start + len(c.target.encode())
        if options == ["-"]:
            continue
        span, issue = actual.pop(0)
        if span != (start, pos):
            return "wrong_span"
        if not valid_review(issue, c.target, options, choices, text[:start]):
            return "wrong_review"
    return "both" if choices else "exact"


def score(cases, output):
    rows = p2.decode_issues(cases, output)
    groups, failures = defaultdict(Counter), {}
    for c in cases:
        result = outcome(c, rows[c.id])
        groups[c.group].update(["total", result])
        if result not in SUCCESS:
            failures[c.id] = result
    return {"groups": groups, "failures": failures}


def replay(binaries, cache, cases, passes):
    # Repeated, warm message workloads. Do not treat these as fresh OOVs.
    streams = {name: [c.text for c in cases if c.group in groups] * 32
               for name, groups in (("single", FLIPS), ("repeated", {"repeated"}))}
    result = {name: defaultdict(list) for name in binaries}
    for i in range(passes):
        for stream, texts in streams.items():
            for name in list(binaries)[::1 if i % 2 == 0 else -1]:
                result[name][stream].append(measure(binaries[name], cache, 256, texts))
    return result


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", type=Path, required=True)
    cli.add_argument("--baseline", type=Path)
    cli.add_argument("--morph-lexicon", type=Path, required=True)
    cli.add_argument("--with-supplement", action="store_true", help="also enable the shipped overlay")
    cli.add_argument("--passes", type=int, default=0, help="Linux warm timings on shipping defaults")
    args = cli.parse_args()
    if args.passes < 0 or (args.passes and not args.with_supplement):
        cli.error("timing requires positive --passes and --with-supplement")
    args.variants = False
    args.audit_fixes = args.without_maps = True
    cases = load_cases()
    binaries = {"baseline": args.baseline} if args.baseline else {}
    binaries["candidate"] = args.orthos
    report = {"fixture_sha256": hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),
              "index_entries": verify_domains(cases, args.baseline or args.orthos, args.morph_lexicon)}
    for name, binary in binaries.items():
        report[name] = p2.run(binary, args, cases, scorer=score)
        report[name]["sha256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    if args.passes:
        report["linux_warm"] = replay(binaries, args.morph_lexicon, cases, args.passes)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    return int(any(r["failures"] or r["auto"]["applied"]
                   for r in (report["candidate"]["chat"], report["candidate"]["without_maps"])))


if __name__ == "__main__":
    raise SystemExit(main())
