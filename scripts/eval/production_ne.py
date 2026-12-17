#!/usr/bin/env python3
"""Score exact chat suggestions, not generic alerts or automatic edits, on full OpenCorpora."""

from __future__ import annotations

import argparse
import csv
import json
import re
import subprocess
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path

FIXTURE = Path(__file__).resolve().parents[2] / "testdata/fixtures/eval/production_ne.tsv"
POSITIVES = {"plain", "combined"}


@dataclass(frozen=True)
class Case:
    id: str
    group: str
    text: str
    target: str = "-"
    replacement: str = "-"


def load_cases():
    with FIXTURE.open(encoding="utf-8", newline="") as file:
        cases = [Case(**dict(row, text=row["text"].replace("\\n", "\n")))
                 for row in csv.DictReader(file, delimiter="\t")]
    pairs = []
    for case in cases:
        if case.group not in POSITIVES | {"clean", "scope", "lexical"}:
            raise ValueError(f"{case.id}: unknown group")
        if case.group != "clean" and case.text.count(case.target) != 1:
            raise ValueError(f"{case.id}: expected a single target")
        if case.group in POSITIVES:
            if not case.replacement.startswith("не "):
                raise ValueError(f"{case.id}: correction must retain negation")
            pairs.append(Case("ok-" + case.id, "paired",
                              case.text.replace(case.target, case.replacement)))
    # Evaluate all misspellings before their corrected pairs can warm the analyzer.
    cases.extend(pairs)
    if len({c.id for c in cases}) != len(cases) or not pairs:
        raise ValueError("duplicate case id or empty challenge")
    return cases


def variants(cases):
    """Stress the same verbs under different separators, case, and controller scope."""
    result = []
    for case in cases:
        if case.group != "combined":
            continue
        for label, prefix in (("tab", "ты\t"), ("nbsp", "ты\u00a0"), ("nnbsp", "ты\u202f"),
                              ("emoji", "😃 Ты "), ("upper", "ТЫ ")):
            word = case.target.upper() if label == "upper" else case.target
            edit = case.replacement.upper() if label == "upper" else case.replacement
            result.append(Case(label + "-" + case.id, "combined", prefix + word, word, edit))
        protected = {
            "person": "мы {}", "alone": "{}", "stop": "ты. {}", "comma": "ты, {}",
            "newline": "ты\n{}", "tag": "ты #{}", "username": "ты @{}", "code": "`ты {}`",
            "email": "ты {}@example.ru", "domain": "ты {}.рф", "identifier": "ты {}_сегодня",
            "mention": "@ты {}", "adverb": "ты уже {}",
        }
        for label, template in protected.items():
            result.append(Case(label + "-" + case.id, "scope",
                               template.format(case.target), case.target))
    result.extend(Case("correct-" + c.id, "paired", "Ты " + c.replacement)
                  for c in cases if c.group == "combined")
    return result


def byte_span(label, text, issue):
    """Check both endpoints, including issues that have no replacement."""
    left, right = issue["span"]["start"], issue["span"]["end"]
    if type(left) is not int or type(right) is not int or not 0 <= left <= right <= len(text):
        raise ValueError(f"{label}: invalid byte span")
    text[:left].decode()
    text[right:].decode()
    return left, right


def assess(case, issues):
    """Score one occurrence. Strict success forbids competing or collateral alerts."""
    text = case.text.encode()
    start = text.find(case.target.encode())
    end = start + len(case.target.encode())
    exact = lost_ne = False
    for issue in issues:
        left, right = byte_span(case.id, text, issue)
        replacement = issue.get("replacement")
        if replacement is None:
            continue
        if case.replacement != "-" and (left, right, replacement) == (start, end, case.replacement):
            exact = True
        if case.group in POSITIVES and left < end and right > start:
            # Inspect each alternative, including partial deletions and broad spans.
            window = (text[min(left, start):left] + replacement.encode()
                      + text[right:max(right, end)]).decode().casefold()
            bare_verb = case.replacement.casefold().removeprefix("не ")
            if not re.search(r"\bне", window) or window in (bare_verb, case.target[2:].casefold()):
                lost_ne = True
    if case.group in POSITIVES:
        passed = exact and len(issues) == 1
    elif case.group == "lexical":
        passed = not issues or (exact and len(issues) == 1)
    else:
        passed = not issues
    return {"passed": passed, "exact": exact, "quiet": not issues, "lost_ne": lost_ne}


def decode_issues(cases, output):
    """Reject missing or malformed JSONL results rather than treating them as silence."""
    rows = {}
    for line in output.splitlines():
        row = json.loads(line)
        if row.get("version") != 1 or "error" in row or not isinstance(row.get("issues"), list):
            raise ValueError(f"unexpected check-jsonl response: {row!r}")
        if row["id"] in rows:
            raise ValueError(f"duplicate response id {row['id']!r}")
        rows[row["id"]] = row["issues"]
    if rows.keys() != {case.id for case in cases}:
        raise ValueError("check-jsonl response IDs do not match the challenge")

    return rows


def score(cases, output):
    rows = decode_issues(cases, output)
    groups = defaultdict(Counter)
    failures = []
    for case in cases:
        issues = rows[case.id]
        result = assess(case, issues)
        groups[case.group].update(total=1, **result)
        if not result["passed"]:
            failures.append({"id": case.id, "text": case.text, "expected": case.replacement,
                             "issues": [{k: i.get(k) for k in ("span", "replacement", "rule_id")}
                                        for i in issues]})
    return {"groups": groups, "failures": failures}


def run(binary, args, cases):
    production = ["--require-production", "--require-indexes", "--require-release",
                  "morph-cache-v2", "--morph-lexicon", str(args.morph_lexicon)]
    if args.no_curated_morph_supplement:
        production.append("--no-curated-morph-supplement")
    status = json.loads(subprocess.check_output(
        [binary, "morph-status", "--format", "json", *production]))
    if not (status["production_ready"] and status["indexes_ready"] and status["explicit_path"]):
        raise ValueError("An explicit, indexed production cache is required")

    def check(batch, *extra):
        requests = "".join(json.dumps({"version": 1, "id": case.id, "text": case.text},
                                      ensure_ascii=False) + "\n" for case in batch)
        output = subprocess.check_output(
            [binary, "check-jsonl", "--no-config", "--profile", "chat", *production, *extra],
            input=requests, encoding="utf-8")
        return score(batch, output)

    fields = ("release_tag", "bytes", "index_bytes", "lemma_index_bytes",
              "curated_project_supplement")
    report = {"binary": binary, "morphology": {k: status[k] for k in fields}, **check(cases)}
    if args.variants:
        report["variants"] = check(variants(cases), "--max-cached-morph-forms", "256")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--orthos", default="orthos", help="CLI under test")
    parser.add_argument("--baseline", help="optional reference CLI; failures here do not gate")
    parser.add_argument("--morph-lexicon", type=Path, required=True,
                        help="installed morph-cache-v2 .bincache with both indexes")
    parser.add_argument("--no-curated-morph-supplement", action="store_true")
    parser.add_argument("--variants", action="store_true",
                        help="also stress casing, scope and literals with a 256-form cache")
    parser.add_argument("--strict", action="store_true",
                        help="fail on any missed correction, competing alert or failed control")
    args = parser.parse_args()
    cases = load_cases()
    report = {}
    if args.baseline:
        report["baseline"] = run(args.baseline, args, cases)
    report["candidate"] = run(args.orthos, args, cases)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    result = report["candidate"]
    failed = result["failures"] or result.get("variants", {}).get("failures")
    return int(args.strict and bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
