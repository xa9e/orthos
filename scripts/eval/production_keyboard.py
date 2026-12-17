#!/usr/bin/env python3
"""Exact Chat edit comparisons for neighboring ЙЦУКЕН keys on full OpenCorpora."""

from __future__ import annotations

import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path

if __package__:
    from . import production_p2 as p2
    from .keyboard_sample import FIXTURE, PHRASES, chat_cases, generated
    from .keyboard_choices import score_choices
    from .benchmark_indexed_lookup import measure
else:
    import production_p2 as p2
    from keyboard_sample import FIXTURE, PHRASES, chat_cases, generated
    from keyboard_choices import score_choices
    from benchmark_indexed_lookup import measure


def totals(groups, keys):
    total = sum((Counter(groups[k]) for k in keys), Counter())
    proposals = total["wrong"] + total["competing"] + total["exact"]
    return {**total, "unique_hit_fraction_of_proposals":
            (round(total["exact"] / proposals, 5) if proposals else None)}


def summarize(report, synthetic):
    groups = report["groups"]
    if synthetic:
        near = [g for g in groups if g.startswith("near_")]
        groups["adjacent"] = totals(groups, near)
    else:
        groups["one_key"] = totals(groups, sorted(PHRASES - {"particle"}))
    return groups


def changes(before, after, cases):
    """Separate added answers from legacy wrong answers that are still present."""
    groups = {}
    for case in cases:
        old = before["failures"].get(case.id)
        new = after["failures"].get(case.id)
        if old == new and before.get("pairs", {}).get(case.id) == after.get("pairs", {}).get(case.id):
            continue
        keys = [case.group]
        if case.group.startswith("near_"):
            keys.append("adjacent")
        if case.group in PHRASES - {"particle"}:
            keys.append("one_key")
        if case.id in after.get("pairs", {}):
            label = "valid_pair" if case.target == "-" else "includes_expected"
        elif case.target == "-":
            label = "new_alert" if new else "now_quiet"
        elif not new:
            label = "exact"
        elif new["outcome"] in {"miss", "alert_only"}:
            label = "now_abstaining"
        else:
            label = new["outcome"]
        for key in keys:
            groups.setdefault(key, Counter()).update([label])
    return {k: totals(groups, [k]) for k in groups}


def replay(binaries, cache, cases, passes):
    words = [c.text for c in cases if c.group.startswith("near_")]
    streams = {"short": ["сегодня " + word for word in words],
               "dense": ["сегодня " + " ".join(words[i:i + 32])
                         for i in range(0, len(words) - 31, 32)]}
    result = {name: {k: [] for k in streams} for name in binaries}
    for n in range(passes):
        order = list(binaries)[::1 if n % 2 == 0 else -1]
        for k, texts in streams.items():
            for name in order:
                result[name][k].append(measure(binaries[name], cache, 256, texts))
    return result


def evaluate(binaries, opts, cases, synthetic=False):
    result = {}
    reports = {}
    def scorer(batch, output):
        return score_choices(batch, output, opts.morph_lexicon)

    for name, binary in binaries.items():
        report = p2.run(str(binary), opts, cases, scorer=scorer)
        reports[name] = report
        result[name] = {"morphology": report["morphology"]}
        for mode in ("chat", "without_maps"):
            if mode not in report:
                continue
            data = report[mode]
            result[name][mode] = {"groups": summarize(data, synthetic)}
            if not synthetic:
                result[name][mode].update(failures=data["failures"], pairs=data["pairs"])
            if "auto" in data:
                result[name][mode]["auto"] = data["auto"]
    failed = False
    if not synthetic:
        # This ambiguity is a product requirement, not a single-choice target.
        result["explicit_example_verified"] = all(
            "k01" in reports["candidate"][mode]["pairs"]
            for mode in ("chat", "without_maps") if mode in reports["candidate"])
        failed = not result["explicit_example_verified"]
    if "baseline" in reports:
        result["comparison"] = {}
        result["changes_by_group"] = {}
        for mode in ("chat", "without_maps"):
            if mode not in reports["candidate"]:
                continue
            diff = p2.compare(reports["baseline"][mode], reports["candidate"][mode])
            result["changes_by_group"][mode] = changes(
                reports["baseline"][mode], reports["candidate"][mode], cases)
            if synthetic:
                # Keep dictionary-derived records local. These IDs can be regenerated.
                diff["recovered"] = len(diff["recovered"])
            result["comparison"][mode] = diff
            failed |= any(v for k, v in diff.items() if k != "recovered")
    return result, failed


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", type=Path, required=True)
    cli.add_argument("--baseline", type=Path)
    cli.add_argument("--morph-lexicon", type=Path, required=True)
    cli.add_argument("--sample", type=int, default=0,
                     help="number of synthetic OOVs per length × position band (six bands)")
    cli.add_argument("--passes", type=int, default=0, help="Linux latency runs on those OOVs")
    cli.add_argument("--without-maps", action="store_true", help="also repeat manual cases without maps")
    cli.add_argument("--audit-fixes", action="store_true", help="preview automatic fixes on manual cases")
    cli.add_argument("--no-supplement", action="store_false", dest="with_supplement")
    cli.add_argument("--no-regressions", action="store_true",
                     help="fail on any manual regression, new bad edit, or new audited auto-edit")
    opts = cli.parse_args()
    opts.variants = False
    if not 0 <= opts.sample <= 4096 or opts.passes < 0 or (opts.passes and opts.sample < 16):
        cli.error("--sample must be 0..4096 (at least 16 with --passes)")
    if opts.passes and not opts.with_supplement:
        cli.error("Linux timing measures the shipping defaults only")
    if opts.no_regressions and not opts.baseline:
        cli.error("--no-regressions requires --baseline")
    binaries = {"baseline": opts.baseline} if opts.baseline else {}
    binaries["candidate"] = opts.orthos
    out = {"fixture_sha256": hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),
           "sha256": {name: hashlib.sha256(b.read_bytes()).hexdigest() for name, b in binaries.items()}}
    out["manual"], failed = evaluate(binaries, opts, chat_cases(opts.morph_lexicon))
    if opts.sample:
        generated_cases = generated(opts.morph_lexicon, opts.sample)
        opts.audit_fixes = opts.without_maps = False
        out["generated"], _ = evaluate(binaries, opts, generated_cases, synthetic=True)
        out["generated"]["source_digest"] = hashlib.sha256(
            "\n".join(f"{c.group}\t{c.text}\t{c.replacement}" for c in generated_cases).encode()
        ).hexdigest()
        if opts.passes:
            out["linux_timing"] = replay(binaries, opts.morph_lexicon, generated_cases, opts.passes)
    print(json.dumps(out, ensure_ascii=False, indent=2))
    return int(opts.no_regressions and failed)


if __name__ == "__main__":
    raise SystemExit(main())
