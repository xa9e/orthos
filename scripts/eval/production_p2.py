#!/usr/bin/env python3
"""Independent chat suggestions on held-out one-edit words and fused pairs, full OpenCorpora."""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import subprocess
import tempfile
from collections import Counter, defaultdict
from pathlib import Path

if __package__:
    from .benchmark_indexed_lookup import contains, full_index
    from .production_ne import Case, byte_span, decode_issues
else:
    from benchmark_indexed_lookup import contains, full_index
    from production_ne import Case, byte_span, decode_issues


FIXTURE = Path(__file__).resolve().parents[2] / "testdata/fixtures/eval/production_p2.tsv"
PARTICLE_FIXTURE = FIXTURE.with_name("production_particles.tsv")
PARTICLES = {"verb_li", "soft_li", "past_by", "pred_li"}
P2 = {"substitute", "transpose", "missing", "extra", "boundary"}
MAP_KINDS = {"confusable_tokens", "phrase_map", "case_sensitive_phrase_map"}
CONTROLS = {"clean", "ambiguous", "informal", "protected", "context", "lexical", "protected_clitic"}
PASS = {"exact", "quiet"}


def load_cases():
    cases = []
    for path in (FIXTURE, PARTICLE_FIXTURE):
        with path.open(encoding="utf-8", newline="") as src:
            cases.extend(Case(**dict(row, text=row["text"].replace("\\n", "\n")))
                         for row in csv.DictReader(src, delimiter="\t"))
    pairs = []
    for c in cases:
        if c.group in P2 | PARTICLES | {"alias", "governed"}:
            if c.text.count(c.target) != 1 or c.replacement in ("-", c.target):
                raise ValueError(f"{c.id}: expected exactly one typo and its correction")
            group = "paired" if c.group in P2 else "paired_" + c.group
            if c.group in PARTICLES:
                group = "paired_particles"
            pairs.append(Case("ok-" + c.id, group, c.text.replace(c.target, c.replacement)))
        elif c.group not in CONTROLS or (c.target, c.replacement) != ("-", "-"):
            raise ValueError(f"{c.id}: malformed control")
    cases.extend(pairs)
    if not pairs or len({c.id for c in cases}) != len(cases):
        raise ValueError("empty challenge or duplicate IDs")
    return cases


def verify_vocabulary(cases, cache):
    """Check novelty independently of the detector and any curated supplement."""
    with Path(str(cache) + ".idx").open("rb") as idx:
        buckets, entries = full_index(idx, cache)

        def known(word):
            return contains(idx, word.lower().replace("ё", "е").encode(), buckets)

        for c in cases:
            if c.group in P2 | PARTICLES and (
                    known(c.target) or not all(map(known, c.replacement.split()))):
                raise ValueError(f"{c.id}: require an OOV typo and indexed corrections")
        return entries


def variants(cases):
    """Same 88 sources, never additional observations in the primary score."""
    for c in cases:
        if c.group not in P2:
            continue
        for name, transform in (("lower", str.lower), ("upper", str.upper)):
            word = transform(c.target)
            yield Case(f"{name}-{c.id}", name, "🙂 " + word, word, transform(c.replacement))
        for name, fmt in (("handle", "@{}"), ("code", "пример: `{}`"),
                          ("file", "{}.txt"), ("tag", "#{}"), ("url", "https://example.org/{}")):
            yield Case(f"{name}-{c.id}", name, fmt.format(c.target))


def outcome(case, issues):
    text = case.text.encode()
    edits = [(*byte_span(case.id, text, i), i.get("replacement")) for i in issues]
    if not edits:
        return "quiet" if case.target == "-" else "miss"
    if all(edit is None for _, _, edit in edits):
        return "alert_only"
    if case.target == "-":
        return "unexpected_edit"
    start = text.index(case.target.encode())
    target = (start, start + len(case.target.encode()), case.replacement)
    if edits == [target]:
        return "exact"
    if target in edits:
        return "competing"
    return "wrong"


def score(cases, output):
    rows = decode_issues(cases, output)
    counts = defaultdict(Counter)
    failures, exact_rules = {}, {}
    for case in cases:
        issues = rows[case.id]
        result = outcome(case, issues)
        counts[case.group].update(["total", result])
        if case.group in P2:
            counts["p2_total"].update(["total", result])
        elif case.group in PARTICLES:
            counts["particles_total"].update(["total", result])
        if result == "exact":
            exact_rules[case.id] = issues[0]["rule_id"]
        elif result not in PASS:
            failures[case.id] = {
                "input": case.text, "expected": case.replacement, "outcome": result,
                "issues": [{k: i.get(k) for k in ("span", "replacement", "rule_id")} for i in issues],
            }
    return {"groups": counts, "exact_rules": exact_rules, "failures": failures}


def compare(baseline, candidate):
    old, new = baseline["failures"], candidate["failures"]
    delta = {
        "recovered": sorted(old.keys() - new.keys()),
        "regressions": sorted(new.keys() - old.keys()),
        "new_bad_edits": sorted(key for key, item in new.items()
                                if item["outcome"] in {"wrong", "unexpected_edit", "competing"}
                                and item != old.get(key)),
    }
    if "auto" in baseline:
        before = baseline["auto"]["applied"]
        after = candidate["auto"]["applied"]
        unexpected = candidate["auto"]["unexpected"]
        delta["new_automatic_edits"] = sorted(
            k for k, v in after.items() if k not in before or (k in unexpected and v != before[k])
        )
    return delta


def preview_fixes(cases, invoke, *options):
    """Preview one file per case. No --in-place, and no user files as inputs."""
    def digest(text):
        return hashlib.sha256(text.encode()).hexdigest()

    applied, unexpected = {}, []
    with tempfile.TemporaryDirectory(prefix="orthos-p2-") as directory:
        pending = {f"{n}.txt": case for n, case in enumerate(cases)}
        for name, case in pending.items():
            (Path(directory) / name).write_bytes(case.text.encode())
        output = invoke("fix-tree", *options, "--quiet", "--format", "jsonl",
                        "--jobs", "1", directory)
        for line in output.splitlines():
            row = json.loads(line)
            case = pending.pop(Path(row["path"]).name)
            if row["written"] or row["source_sha256"] != digest(case.text):
                raise ValueError(f"{case.id}: invalid fix preview")
            if row["source_sha256"] != row["result_sha256"]:
                applied[case.id] = row["result_sha256"]
                correct = case.text.replace(case.target, case.replacement)
                if case.target == "-" or digest(correct) != row["result_sha256"]:
                    unexpected.append(case.id)
        if pending:
            raise ValueError("missing files in fix-tree preview")
    return {"total": len(cases), "applied": applied, "unexpected": sorted(unexpected)}


def run(binary, args, cases, *, scorer=score):
    # Prevent an ambient resource override from giving both versions today's rules.
    env = dict(os.environ)
    env.pop("ORTHOS_HOME", None)

    def invoke(*command, requests=None):
        return subprocess.check_output([binary, *command], env=env, input=requests,
                                       encoding="utf-8", timeout=120)

    production = ["--require-production", "--require-indexes", "--require-release",
                  "morph-cache-v2", "--morph-lexicon", str(args.morph_lexicon)]
    if not args.with_supplement:
        production.append("--no-curated-morph-supplement")
    status = json.loads(invoke("morph-status", "--format", "json", *production))
    if (not all(status[k] for k in ("production_ready", "indexes_ready", "full_opencorpora",
                                    "explicit_path"))
            or status["curated_project_supplement"] != args.with_supplement):
        raise ValueError("expected explicit full, indexed production morphology")
    common = ["--no-config", "--profile", "chat"]

    def check(batch, *extra, audit=False):
        requests = "".join(json.dumps({"version": 1, "id": c.id, "text": c.text},
                                      ensure_ascii=False) + "\n" for c in batch)
        options = [*common, *production, *extra]
        result = scorer(batch, invoke("check-jsonl", *options, requests=requests))
        if audit:
            result["auto"] = preview_fixes(batch, invoke, *options)
        return result

    fields = ("release_tag", "bytes", "index_bytes", "lemma_index_bytes", "full_opencorpora",
              "curated_project_supplement")
    report = {"binary": str(binary), "morphology": {k: status[k] for k in fields},
              "chat": check(cases, audit=args.audit_fixes)}
    if args.without_maps:
        rules = json.loads(invoke("list-rules", *common, "--format", "json"))
        excluded = [r["rule_id"] for r in rules if r["detector_kind"] in MAP_KINDS]
        if not excluded:
            raise ValueError("no table rules selected for ablation")
        report["excluded_maps"] = len(excluded)
        report["without_maps"] = check(cases, "--exclude-rule", ",".join(excluded),
                                       audit=args.audit_fixes)
    if args.variants:
        report["variants"] = check(list(variants(cases)), "--max-cached-morph-forms", "256")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--orthos", default="orthos")
    parser.add_argument("--baseline")
    parser.add_argument("--morph-lexicon", type=Path, required=True)
    parser.add_argument("--with-supplement", action="store_true",
                        help="also use the project supplement, as shipped")
    parser.add_argument("--without-maps", action="store_true",
                        help="repeat with the three exact table detector kinds excluded")
    parser.add_argument("--audit-fixes", action="store_true",
                        help="separately preview automatic fixes on the primary fixtures")
    parser.add_argument("--variants", action="store_true", help="also stress casing and literals")
    parser.add_argument("--no-regressions", action="store_true",
                        help="fail on newly failed cases and new bad edits, not retained misses")
    args = parser.parse_args()
    if args.no_regressions and not args.baseline:
        parser.error("--no-regressions requires --baseline")
    cases = load_cases()
    result = {"fixture_sha256": hashlib.sha256(FIXTURE.read_bytes()).hexdigest(),
              "particle_sha256": hashlib.sha256(PARTICLE_FIXTURE.read_bytes()).hexdigest(),
              "index_entries": verify_vocabulary(cases, args.morph_lexicon)}
    if args.baseline:
        result["baseline"] = run(args.baseline, args, cases)
    result["candidate"] = run(args.orthos, args, cases)
    deltas = {}
    if args.baseline:
        for mode in ("chat", "without_maps", "variants"):
            if mode in result["candidate"]:
                deltas[mode] = compare(result["baseline"][mode], result["candidate"][mode])
        result["comparison"] = deltas
    print(json.dumps(result, ensure_ascii=False, indent=2))
    regression = any(items for d in deltas.values() for key, items in d.items()
                     if key != "recovered")
    return int(args.no_regressions and regression)


if __name__ == "__main__":
    raise SystemExit(main())
