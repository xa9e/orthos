#!/usr/bin/env python3
"""Chat A/B on three edits, with repetitions as policy controls, not corrections.

Synthetic examples share 32 clean anchors: do not pool them with natural data.
Optional external file (MIT; do not put it in the repository):
https://huggingface.co/datasets/ai-forever/spellcheck_benchmark/resolve/3395aa540689e4393c3e18d063e73a5b99d7f047/data/RUSpellRU/test.json

RUSpellRU: retain intact unchanged sources and sentences whose *only* change
is one Cyrillic token, occurring once, with exactly one insertion, deletion,
or adjacent transposition. Score repeated-letter deletion separately under
the no-collapse policy, not the corpus reference. No examples are selected by
detector output, vocabulary membership or length. This subset of social
blogs is not a measure of typo frequency, modern messages or overall recall.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
from collections import Counter, defaultdict
from pathlib import Path

if __package__:
    from . import production_p2 as p2
    from .keyboard_ambiguity import inventory
    from .keyboard_choices import normalized
    from .keyboard_sample import NEAR
else:
    import production_p2 as p2
    from keyboard_ambiguity import inventory
    from keyboard_choices import normalized
    from keyboard_sample import NEAR

FIXTURE = p2.FIXTURE.with_name("v7_edits.tsv")
RUSPELL_SHA = "e6435c9b0d0b78efea114856f9ba3ea7f89e3733d293e247edbb407b5f64d9c9"
EXPRESSIVE = ("привеет", "спасииибо", "урааа", "крутооо", "даа", "нееет", "ну спасибооо", "тааак")


def edit(source, gold):
    """Directional: missing means a character is absent from the typed token."""
    if abs(len(source) - len(gold)) == 1:
        long, short = sorted((source, gold), key=len, reverse=True)
        ways = sum(long[:i] + long[i+1:] == short for i in range(len(long)))
        if ways:
            if long == gold:
                return "missing"
            return "repeat" if ways > 1 else "extra"
    if len(source) == len(gold) and source != gold:
        if any(source[:i] + source[i:i+2][::-1] + source[i+2:] == gold
               for i in range(len(source) - 1)):
            return "transpose"
    return None


def social_case(num, source, gold):
    label = f"ru-{num}"
    source, gold = source.lstrip("\ufeff"), gold.lstrip("\ufeff")
    if source == gold:
        return p2.Case(label, "social.unchanged", source)
    a, b = (re.split("([а-яА-ЯёЁ]+)", text) for text in (source, gold))
    changes = [i for i, (s, t) in enumerate(zip(a, b)) if s != t]
    if len(a) != len(b) or len(changes) != 1 or changes[0] % 2 == 0:
        return None
    s, t = a[changes[0]], b[changes[0]]
    kind = edit(s, t)
    if not kind or source.count(s) != 1:
        return None
    if kind == "repeat":
        return p2.Case(label, "social.repeat", source)
    return p2.Case(label, "social." + kind, source, s, t)


def social_cases(path):
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != RUSPELL_SHA:
        raise ValueError("expected the pinned RUSpellRU test.json; see module docstring")
    for num, line in enumerate(raw.splitlines(), 1):
        row = json.loads(line)
        case = social_case(num, row["source"], row["correction"])
        if case:
            yield case


def synthetic():
    with FIXTURE.open(encoding="utf-8", newline="") as src:
        rows = list(csv.DictReader(src, delimiter="\t"))
    for row in rows:
        num, word, text = row["id"], row["target"], row["text"]
        if text.count(word) != 1:
            raise ValueError("invalid anchor " + num)
        i = len(word) // 2
        left, key, right = word[:i], word[i], word[i+1:]
        extra = next(c for c in NEAR[key]["direct"] + NEAR[key]["diag"] if c != right[0])
        for kind, typo in (("missing", left + right),
                           ("extra", left + key + extra + right),
                           ("transpose", left + right[0] + key + right[1:])):
            source = text.replace(word, typo)
            if edit(typo, word) != kind or source.count(typo) != 1:
                raise ValueError(f"invalid {kind} mutation {num}")
            yield p2.Case(f"{kind}-{num}", "synthetic." + kind, source, typo, word)
        yield p2.Case("repeat-" + num, "synthetic.repeat", text.replace(word, left + key*2 + right))
        yield p2.Case("code-" + num, "synthetic.code", "`" + left + right + "`")
        yield p2.Case("clean-" + num, "synthetic.clean", text)
    for num, text in enumerate(EXPRESSIVE):
        yield p2.Case(f"expressive-{num}", "synthetic.expressive", text)


def legacy():
    """The historical 88-slot P2 denominator is unchanged in production_p2.py."""
    for c in p2.load_cases():
        if c.group not in p2.P2:
            continue
        if edit(c.target, c.replacement.replace(" ", "")) == "repeat":
            yield p2.Case("p2-" + c.id, "p2.repeat", c.text)
        else:
            yield p2.Case("p2-" + c.id, "p2.remaining", c.text, c.target, c.replacement)


def oracle(cases, cache):
    """Offline surface oracle, NOT a trace of candidates visited by production."""
    with Path(str(cache) + ".idx").open("rb") as index:
        buckets, entries = p2.full_index(index, cache)

        def known(word):
            return p2.contains(index, word.encode(), buckets)

        labels = {}
        for c in cases:
            if c.target == "-" or c.group.startswith("p2."):
                continue
            s, t = (w.lower().replace("ё", "е") for w in (c.target, c.replacement))
            if not known(t):
                label = "gold_not_in_index"
            elif known(s):
                label = "source_known"
            else:
                options = set().union(*inventory(s, known).values())
                if t not in options:
                    raise ValueError(f"{c.id}: gold not a one-edit neighbour")
                label = "unique_index_surface" if len(options) == 1 else "several_index_surfaces"
            labels[c.id] = label
        return entries, labels


def score(cases, output, labels):
    """Exact requires the correct UTF-8 byte span and no collateral findings."""
    rows = p2.decode_issues(cases, output)
    groups, misses, records = defaultdict(Counter), defaultdict(Counter), {}
    collapses = Counter()
    for c in cases:
        issues = [normalized(i) for i in rows[c.id]]
        result = p2.outcome(c, issues)
        # A two-option menu is not a single answer. Even without an automatic
        # edit it is a visible suggestion, not silent abstention.
        if any(i.get("alternatives") for i in issues):
            result = "menu"
        text = c.text.encode()
        edits = []
        if c.target != "-":
            start = text.index(c.target.encode())
            end = start + len(c.target.encode())
            if issues and not any(i["span"]["start"] < end and start < i["span"]["end"]
                                   for i in issues):
                result = "off_target"
        collapsed = False
        for issue in issues:
            left, right = p2.byte_span(c.id, text, issue)
            offer = issue.get("replacement")
            choices = issue.get("alternatives", [])
            source = text[left:right].decode()
            if any(edit(source, word.replace(" ", "")) == "repeat"
                   for word in choices + ([offer] if offer else [])):
                collapsed = True
            # Keep only *other* edits for A/B. A newly correct target with
            # an unchanged unrelated warning is not a newly bad suggestion.
            if c.target == "-" or (left, right, offer) != (start, end, c.replacement):
                edits.append([left, right, issue["rule_id"], offer, choices])
        if collapsed:
            collapses[c.group] += 1
        groups[c.group].update(["total", result])
        if c.id in labels and result not in {"exact", "competing"}:
            misses[c.group][labels[c.id]] += 1
        records[c.id] = (result, edits)
    return {"groups": groups, "miss_inventory": misses, "records": records,
            "repetition_deletions": collapses}


def compare(cases, before, after):
    delta = defaultdict(list)
    for c in cases:
        old, new = before["records"][c.id], after["records"][c.id]
        if old != new:
            if ((old[0] in p2.PASS and old[0] != new[0]) or
                    (old[0] == "competing" and new[0] not in {"exact", "competing"})):
                delta["lost_pass"].append(c.id)
            if new[0] in p2.PASS and old[0] != new[0]:
                delta["recovered"].append(c.id)
            # A pre-existing edit can become review-only under a different
            # rule ID. Keep provenance changes apart from new text offers.
            for issue in new[1]:
                if issue in old[1]:
                    continue
                left, right, _, offer, choices = issue
                if any((left, right, offer, choices) == (a, b, text, menu)
                       for a, b, _, text, menu in old[1]):
                    delta["rule_changed_same_offer"].append(c.id)
                else:
                    delta["new_nonexact_alert"].append(c.id)
                    break
        if "auto" in after:
            ref, got = (r["auto"]["applied"].get(c.id) for r in (before, after))
            if got and ref != got:
                delta["new_or_changed_auto"].append(c.id)
            elif ref and not got:
                delta["removed_auto"].append(c.id)
    return delta


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", type=Path, required=True)
    cli.add_argument("--baseline", type=Path)
    cli.add_argument("--morph-lexicon", type=Path, required=True)
    cli.add_argument("--ruspellru", type=Path, help="optional pinned social test JSONL")
    cli.add_argument("--without-maps", action="store_true", help="also run without table rules")
    cli.add_argument("--no-supplement", action="store_false", dest="with_supplement")
    cli.add_argument("--audit-fixes", action="store_true", help="also preview fix-tree")
    cli.add_argument("--no-regressions", action="store_true")
    args = cli.parse_args()
    if args.no_regressions and not args.baseline:
        cli.error("--no-regressions requires --baseline")
    args.variants = False
    cases = [*synthetic(), *legacy()]
    if args.ruspellru:
        cases.extend(social_cases(args.ruspellru))
    if len({c.id for c in cases}) != len(cases):
        raise ValueError("duplicate case IDs")
    entries, labels = oracle(cases, args.morph_lexicon)
    inventory_counts = defaultdict(Counter)
    for case in cases:
        if case.id in labels:
            inventory_counts[case.group][labels[case.id]] += 1
    result = {"index_entries": entries, "case_count": len(cases),
              "surface_inventory": inventory_counts,
              "fixture_sha256": hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),
              "ruspellru_sha256": RUSPELL_SHA if args.ruspellru else None}
    modes = ["chat", "without_maps"] if args.without_maps else ["chat"]
    for name, binary in (("baseline", args.baseline), ("candidate", args.orthos)):
        if binary:
            result[name] = p2.run(binary, args, cases, scorer=lambda batch, output: score(
                batch, output, labels))
            result[name]["sha256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    failed = False
    for mode in modes:
        if args.baseline:
            delta = compare(cases, result["baseline"][mode], result["candidate"][mode])
            result.setdefault("comparison", {})[mode] = delta
            failed |= any(delta.get(k) for k in (
                "lost_pass", "new_nonexact_alert", "new_or_changed_auto"))
        for name in ("baseline", "candidate"):
            if name not in result:
                continue
            data = result[name][mode]
            data.pop("records")  # No public examples, dictionary rows or suggested text in output.
            if args.audit_fixes:
                edits = data.pop("auto")["applied"]
                data["automatic_by_group"] = Counter(c.group for c in cases if c.id in edits)
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return int(args.no_regressions and failed)


if __name__ == "__main__":
    raise SystemExit(main())
