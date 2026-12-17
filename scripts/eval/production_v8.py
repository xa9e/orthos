#!/usr/bin/env python3
"""Frozen grammar contrasts on indexed OpenCorpora. See v8_grammar.md by the fixture."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
from collections import Counter, defaultdict
from dataclasses import replace
from pathlib import Path

if __package__:
    from . import production_school as school
else:
    import production_school as school

FIXTURE = school.FIXTURE.with_name("v8_grammar.tsv")
V9_FIXTURE = FIXTURE.with_name("v9_grammar.tsv")
V10_FIXTURE = FIXTURE.with_name("v10_grammar.tsv")
V11_FIXTURE = FIXTURE.with_name("v11_purpose.tsv")
EXACT_OFFER = {"exact", "exact_with_other"}
BLOCK = {"lost_exact", "lost_offer", "lost_choice", "new_clean_signal",
         "new_wrong_offer", "new_collateral", "new_or_changed_auto", "review_only_applied"}


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def evaluate(case, issues, applied):
    """Score the visible result, individual side effects and real fix-tree preview separately."""
    primary, punctuation, other = [], [], []
    raw = case.text.encode()
    review_only = review_only_applied = False
    for issue in issues:
        left, right = school.byte_span(case.id, raw, issue)
        rule = issue["rule_id"]
        if rule.startswith("ru.punctuation."):
            punctuation.append(rule)
            continue
        primary.append(issue)
        outcome = school.assess(case, [issue])
        replacement = issue.get("replacement")
        facts = (issue.get("proof") or {}).get("facts", ())
        if any(f["key"] == "edit_policy" and f["value"] == "review_only" for f in facts):
            review_only = True
            if replacement is not None:
                text = raw[:left] + replacement.encode() + raw[right:]
                review_only_applied |= hashlib.sha256(text).hexdigest() == applied
        if outcome != "exact":
            # Preserve the offer, not the detector ID, for item-level A/B.
            choices = school.normalized(issue).get("alternatives", ())
            if choices and outcome == "target_alert_only":
                outcome = "wrong_menu"
            other.append((outcome, left, right, replacement, tuple(choices)))
    bulk = "unchanged"
    if applied is not None:
        bulk = "exact" if applied in {digest(t) for t in case.corrected} else "unexpected"
    return {"result": school.assess(case, primary), "bulk": bulk, "applied": applied,
            "review_only": review_only, "review_only_applied": review_only_applied,
            "other": other, "rules": sorted({i["rule_id"] for i in primary}),
            "punctuation_rules": sorted(set(punctuation))}


def score(cases, issues, applied):
    groups, rows = defaultdict(Counter), {}
    for case in cases:
        row = evaluate(case, issues[case.id], applied.get(case.id))
        rows[case.id] = row
        tags = ["total", row["result"], "bulk_" + row["bulk"]]
        if row["review_only"]:
            tags.append("with_review_only")
        if row["punctuation_rules"]:
            tags.append("with_punctuation")
        # Non-exclusive side effects count once per case, even with an exact offer.
        seen = {issue[0] for issue in row["other"]}
        for kind, label in (("unrelated_only", "with_collateral"),
                            ("wrong_target", "with_wrong_offer"),
                            ("target_alert_only", "with_target_warning"),
                            ("wrong_menu", "with_wrong_menu")):
            if kind in seen:
                tags.append(label)
        layer = "error" if case.answers else "clean"
        for key in ("all", "topic/" + case.topic, "kind/" + case.kind):
            groups[layer + "/" + key].update(tags)
    return {"groups": groups, "rows": rows}


def signals(row):
    # Also accept reports loaded back from JSON.
    return Counter((kind, l, r, repl, tuple(options))
                   for kind, l, r, repl, options in row["other"])


def compare(before, after):
    """Do not let unrelated improvements buy back a new regression."""
    delta = defaultdict(list)
    for cid, old in before["rows"].items():
        new = after["rows"][cid]
        a, b = old["result"], new["result"]
        if a != b:
            if a == "exact":
                delta["lost_exact"].append(cid)
            if b == "exact":
                delta["gained_exact"].append(cid)
            if a in EXACT_OFFER and b not in EXACT_OFFER:
                delta["lost_offer"].append(cid)
            if a == "exact_among_choices" and b not in EXACT_OFFER:
                delta["lost_choice"].append(cid)
            if b == "quiet":
                delta["restored_quiet"].append(cid)
        # Count multiplicity. Replacing an existing generic warning by a
        # different generic warning isn't itself an exact fix or a regression.
        added = signals(new) - signals(old)
        flags = set()
        for outcome, *_ in added:
            if outcome.startswith("clean_"):
                flags.add("new_clean_signal")
            elif outcome == "unrelated_only":
                flags.add("new_collateral")
            elif outcome in {"wrong_target", "wrong_menu"}:
                flags.add("new_wrong_offer")
            elif outcome == "target_alert_only":
                flags.add("new_target_warning")
        for key in flags:
            delta[key].append(cid)
        if old["applied"] != new["applied"]:
            if old["bulk"] == "unexpected" and new["bulk"] == "exact":
                delta["repaired_auto"].append(cid)
            else:
                delta["new_or_changed_auto" if new["applied"] else "removed_auto"].append(cid)
        if new["review_only_applied"]:
            delta["review_only_applied"].append(cid)
    return dict(delta)


def run(binary, cache, suites, profiles):
    env = dict(os.environ)
    env.pop("ORTHOS_HOME", None)

    def invoke(*args, requests=None):
        return subprocess.check_output([str(binary), *args], input=requests, env=env,
                                       encoding="utf-8", timeout=120)

    spec = ["--require-production", "--require-indexes", "--require-release", "morph-cache-v2",
            "--morph-lexicon", str(cache)]
    status = json.loads(invoke("morph-status", "--format", "json", *spec))
    if not all(status[k] for k in ("production_ready", "indexes_ready", "full_opencorpora",
                                    "explicit_path", "curated_project_supplement")):
        raise ValueError("Expected explicit, full indexed OpenCorpora with shipped overlay")
    report = {"sha256": school.sha(binary), "morphology": {k: status[k] for k in
              ("release_tag", "bytes", "index_bytes", "lemma_index_bytes", "full_opencorpora",
               "curated_project_supplement")}}
    for name, cases in suites.items():
        report[name] = {}
        requests = "".join(json.dumps({"version": 1, "id": c.id, "text": c.text},
                                      ensure_ascii=False) + "\n" for c in cases)
        preview = [school.Case(c.id, c.topic, c.text) for c in cases]
        for profile in profiles:
            flags = ["--profile", profile.split("_")[0], "--no-config"]
            if profile.endswith("_without_maps"):
                rules = json.loads(invoke("list-rules", *flags, "--format", "json"))
                maps = {"confusable_tokens", "phrase_map", "case_sensitive_phrase_map"}
                exclude = [r["rule_id"] for r in rules if r["detector_kind"] in maps]
                if not exclude:
                    raise ValueError("No map rules to ablate")
                flags.extend(["--exclude-rule", ",".join(exclude)])
            output = invoke("check-jsonl", *flags, *spec, requests=requests)
            issues = school.decode_issues(cases, output)
            # preview_fixes checks the file set and source digests. Use its
            # output hashes, not its legacy single-reference accuracy label.
            applied = school.preview_fixes(preview, invoke, *flags, *spec)["applied"]
            report[name][profile] = score(cases, issues, applied)
    return report


def as_message(case):
    """Same task without the usual initial capital and final period, never extra evidence."""
    def lower_initial(text):
        return text[:1].lower() + text[1:]

    text = lower_initial(case.text.removesuffix("."))
    if case.end is not None and case.end > len(text):
        raise ValueError(f"{case.id}: target overlaps the final period")
    answers = tuple(map(lower_initial, case.answers)) if case.start == 0 else case.answers
    return replace(case, text=text, answers=answers)


def load_suites(with_v9, *, with_v10=False, with_v11=False, chat_style=False):
    paths = {"school": school.FIXTURE, "holdout": FIXTURE}
    if with_v9 or with_v10 or with_v11:
        paths["v9"] = V9_FIXTURE
    if with_v10 or with_v11:
        paths["v10"] = V10_FIXTURE
    if with_v11:
        paths["v11"] = V11_FIXTURE
    suites = {}
    seen = set()
    for name, path in paths.items():
        cases = school.load_cases(path)
        if chat_style:
            cases = [as_message(c) for c in cases]
        texts = {c.text for c in cases}
        if len(texts) != len(cases) or seen.intersection(texts):
            raise ValueError(f"Overlapping grammar suites: {name}")
        seen.update(texts)
        suites[name] = cases
    return paths, suites


def paired_results(cases, rows):
    """Would the exact suggestion leave *every* valid variant alone on a second pass?"""
    controls = {c.text: rows[c.id] for c in cases if c.kind == "paired"}
    unsafe = {}
    total = exact = 0
    for case in cases:
        if not case.answers:
            continue
        total += 1
        issue = rows[case.id]
        if issue["result"] != "exact":
            continue
        exact += 1
        reasons = set()
        if issue["bulk"] == "unexpected":
            reasons.add("unexpected_bulk_on_source")
        for text in case.corrected:
            if controls[text]["result"] != "quiet":
                reasons.add("signal_on_answer")
            if controls[text]["bulk"] != "unchanged":
                reasons.add("bulk_on_answer")
        if reasons:
            unsafe[case.id] = sorted(reasons)
    return {"total": total, "exact": exact, "safe_exact": exact - len(unsafe), "unsafe": unsafe}


def family_results(cases, rows):
    """Report transfer and safety together without pooling the three v10 challenges."""
    families = defaultdict(list)
    for c in cases:
        if c.topic.startswith("relative_"):
            name = "relative"
        elif c.topic.startswith("roles_"):
            name = "roles"
        elif c.topic in ("purpose_infinitive", "purpose_clause", "pronoun_particle"):
            name = "chtoby"
        else:
            raise ValueError(f"{c.id}: unexpected v10 topic: {c.topic}")
        families[name].append(c)
    result = {}
    for name, items in families.items():
        clean = [rows[c.id] for c in items if not c.answers]
        result[name] = {
            "paired": paired_results(items, rows),
            "clean": {"total": len(clean), "quiet": sum(r["result"] == "quiet" for r in clean),
                      "bulk_changed": sum(r["bulk"] != "unchanged" for r in clean)},
        }
    return result


def morph_hashes(cache):
    """Record actual input bytes, not just the release tag and component sizes."""
    def sha256(path):
        h = hashlib.sha256()
        with path.open("rb") as src:
            for chunk in iter(lambda: src.read(1024 * 1024), b""):
                h.update(chunk)
        return h.hexdigest()

    return {key: sha256(Path(str(cache) + suffix)) for key, suffix in
            (("lexicon", ""), ("index", ".idx"), ("lemma_index", ".lidx"))}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", type=Path, required=True)
    cli.add_argument("--baseline", type=Path, required=True)
    cli.add_argument("--morph-lexicon", type=Path, required=True)
    cli.add_argument("--without-maps", action="store_true", help="also run the map ablation")
    cli.add_argument("--no-regressions", action="store_true", help="fail on item-level regressions")
    cli.add_argument("--with-v9", action="store_true",
                     help="add the frozen 0.9 contrasts and per-suite paired checks")
    cli.add_argument("--with-v10", action="store_true",
                     help="include v9 + v10, v10 family counts and morphology SHA-256")
    cli.add_argument("--with-v11", action="store_true",
                     help="include earlier suites and the initial purpose contrasts")
    cli.add_argument("--chat-style", action="store_true",
                     help="separate Chat replay with first character lowercased and final period removed")
    args = cli.parse_args()
    paths, suites = load_suites(args.with_v9, with_v10=args.with_v10, with_v11=args.with_v11,
                               chat_style=args.chat_style)
    profiles = ["chat"] if args.chat_style else ["chat", "strict"]
    if args.without_maps:
        profiles += [p + "_without_maps" for p in profiles]
    report = {"fixture_sha256": {name: school.sha(path) for name, path in paths.items()}}
    if args.with_v10 or args.with_v11:
        report["morph_sha256"] = morph_hashes(args.morph_lexicon)
    if args.chat_style:
        report["input_variant"] = "lower_initial_no_final_period"
    for label, binary in (("baseline", args.baseline), ("candidate", args.orthos)):
        report[label] = run(binary, args.morph_lexicon, suites, profiles)
        if args.with_v9 or args.with_v10 or args.with_v11:
            for name, cases in suites.items():
                for data in report[label][name].values():
                    data["paired"] = paired_results(cases, data["rows"])
                    if name == "v10":
                        data["families"] = family_results(cases, data["rows"])
    if report["baseline"]["morphology"] != report["candidate"]["morphology"]:
        raise ValueError("Morphology differs across A/B runs")
    if (args.with_v10 or args.with_v11) and report["morph_sha256"] != morph_hashes(args.morph_lexicon):
        raise ValueError("Morphology bytes changed during A/B")
    failed = False
    report["comparison"] = {}
    for name in suites:
        report["comparison"][name] = {}
        for profile in profiles:
            changes = compare(report["baseline"][name][profile], report["candidate"][name][profile])
            report["comparison"][name][profile] = changes
            failed |= bool(BLOCK.intersection(changes))
    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))
    return int(args.no_regressions and failed)


if __name__ == "__main__":
    raise SystemExit(main())
