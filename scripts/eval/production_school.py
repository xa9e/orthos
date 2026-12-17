#!/usr/bin/env python3
"""Textbook-derived standalone proofreading contrasts, not school quiz answering."""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import re
import subprocess
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path

if __package__:
    from .keyboard_choices import normalized
    from .production_ne import Case, byte_span, decode_issues
    from .production_p2 import preview_fixes
else:
    from keyboard_choices import normalized
    from production_ne import Case, byte_span, decode_issues
    from production_p2 import preview_fixes

FIXTURE = Path(__file__).resolve().parents[2] / "testdata/fixtures/eval/school_russian.tsv"
MARK = re.compile(r"\{([^{}|]+)\|([^{}|]+)\}")
BANDS = ("5-7", "8-9", "10-11")
SOURCES = {
    "orthos-original",
    "gramota-ne", "gramota-tsya", "gramota-nn", "fipi-oge-spelling", "fipi-oge-norms",
    "fipi-ege-morph", "fipi-ege-syntax", "rozental-2001",
    "edsoo-8-1", "edsoo-9-119", "edsoo-9-2", "edsoo-10-2",
    "edsoo-10-29", "edsoo-10-3", "edsoo-11-8", "edsoo-11-2",
}
# Third-party task excerpts are isolated from original source-derived examples.
EXCERPT_IDS = {"rt01", "rt02", "rt03", "rt04", "rt05", "rt06"}


@dataclass(frozen=True)
class Item:
    id: str
    band: str
    topic: str
    source: str
    text: str
    start: int | None
    end: int | None
    answers: tuple[str, ...]
    kind: str

    @property
    def corrected(self):
        if not self.answers:
            return ()
        return tuple(self.text[:self.start] + answer + self.text[self.end:] for answer in self.answers)


def load_cases(path=FIXTURE):
    cases, clean = [], []
    ids = set()
    with path.open(encoding="utf-8", newline="") as src:
        for row in csv.DictReader(src, delimiter="\t"):
            name, band, topic, source, text = (row[key] for key in
                                              ("id", "band", "topic", "source", "template"))
            if not name or name in ids or band not in BANDS or source not in SOURCES or not topic:
                raise ValueError(f"Bad or duplicate fixture {name!r}")
            ids.add(name)
            if name.startswith("ok"):
                if "{" in text or "|" in text or "}" in text or not text:
                    raise ValueError(f"Malformed clean control {name}")
                clean.append(Item(name, band, topic, source, text, None, None, (), "contrast"))
                continue
            marks = list(MARK.finditer(text))
            if len(marks) != 1:
                raise ValueError(f"Expected exactly one answer slot in {name}")
            m = marks[0]
            prefix, suffix = text[:m.start()], text[m.end():]
            bad, choices = m.groups()
            answers = tuple(choices.split(";"))
            if not all(answers) or len(set(answers)) != len(answers) or bad in answers:
                raise ValueError(f"Invalid answer key in {name}")
            if any(ch in prefix + suffix for ch in "{}|"):
                raise ValueError(f"Stray delimiters in {name}")
            case = Item(name, band, topic, source, prefix + bad + suffix, len(prefix),
                        len(prefix) + len(bad), answers, "excerpt" if name in EXCERPT_IDS else "adapted")
            cases.append(case)
            # All gold answers must be protected, not just the first one.
            for idx, corrected in enumerate(case.corrected, 1):
                clean.append(Item(f"gold-{name}-{idx}", band, topic, source, corrected,
                                  None, None, (), "paired"))
    combined = cases + clean
    if not cases or len({case.id for case in combined}) != len(combined):
        raise ValueError("Empty or non-unique challenge")
    if len({case.text for case in combined}) != len(combined):
        raise ValueError("Duplicate challenge texts")
    return combined


def assess(case, issues):
    raw = case.text.encode("utf-8")
    spans = [(i, *byte_span(case.id, raw, i)) for i in issues]
    if not case.answers:
        return "quiet" if not issues else ("clean_edit" if any(i.get("replacement") is not None for i in issues)
                                            else "clean_alert")
    allowed = {s.encode("utf-8") for s in case.corrected}
    start = len(case.text[:case.start].encode("utf-8"))
    end = len(case.text[:case.end].encode("utf-8"))
    exact_items = exact_choices = target_edits = target_alerts = 0
    for issue, left, right in spans:
        overlap = left < end and right > start or left == right and start <= left <= end
        choice = issue.get("replacement")
        if choice is None:
            target_alerts += overlap
            options = normalized(issue).get("alternatives")
            if options is not None:
                if (not isinstance(options, list) or len(options) != 2
                        or not all(isinstance(s, str) for s in options) or len(set(options)) != 2):
                    raise ValueError(f"{case.id}: invalid keyboard choices")
                exact_choices += overlap and any(
                    raw[:left] + option.encode("utf-8") + raw[right:] in allowed for option in options)
            continue
        if raw[:left] + choice.encode("utf-8") + raw[right:] in allowed:
            exact_items += 1
        else:
            target_edits += overlap
    if exact_items:
        return "exact" if exact_items == len(issues) else "exact_with_other"
    if exact_choices:
        return "exact_among_choices"
    if target_edits:
        return "wrong_target"
    if target_alerts:
        return "target_alert_only"
    return "unrelated_only" if issues else "miss"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(binary, cache, cases, profile, ablation):
    env = os.environ.copy()
    env.pop("ORTHOS_HOME", None)

    def invoke(*args, requests=None):
        return subprocess.check_output([str(binary), *args], input=requests, text=True,
                                       encoding="utf-8", timeout=120, env=env)

    spec = ["--require-production", "--require-indexes", "--require-release", "morph-cache-v2",
            "--morph-lexicon", str(cache)]
    status = json.loads(invoke("morph-status", "--format", "json", *spec))
    if not all(status[k] for k in ("production_ready", "indexes_ready", "full_opencorpora", "explicit_path")):
        raise ValueError("Expected a full indexed OpenCorpora cache")
    flags = ["--profile", profile, "--no-config"]
    if ablation:
        maps = {"confusable_tokens", "phrase_map", "case_sensitive_phrase_map"}
        rulelist = json.loads(invoke("list-rules", *flags, "--format", "json"))
        disabled = [r["rule_id"] for r in rulelist if r["detector_kind"] in maps]
        if not disabled:
            raise ValueError("No exact map rules found for ablation")
        flags.extend(["--exclude-rule", ",".join(disabled)])
    requests = "".join(json.dumps({"version": 1, "id": c.id, "text": c.text}, ensure_ascii=False) + "\n"
                       for c in cases)
    output = decode_issues(cases, invoke("check-jsonl", *flags, *spec, requests=requests))
    groups = defaultdict(Counter)
    detail = {}
    for case in cases:
        issues = output[case.id]
        # Report punctuation separately without giving it weight in this stage.
        # Keep other diagnostics, e.g. typography or spelling, as collateral.
        punctuation = [i for i in issues if i["rule_id"].startswith("ru.punctuation.")]
        primary = [i for i in issues if not i["rule_id"].startswith("ru.punctuation.")]
        result = assess(case, primary)
        layer = "error" if case.answers else "clean"
        for key in (f"{layer}/all", f"{layer}/band/{case.band}", f"{layer}/topic/{case.topic}",
                    f"{layer}/kind/{case.kind}"):
            groups[key].update(["total", result])
        detail[case.id] = {"result": result, "band": case.band, "topic": case.topic,
                           "kind": case.kind, "source": case.source,
                           "rules": sorted({i["rule_id"] for i in primary}),
                           "punctuation_rules": sorted({i["rule_id"] for i in punctuation})}
    # Bulk editing must never damage a known-correct control. Score its result
    # separately: available manual hints are not the same as completed fixes.
    controls = [Case(c.id, "clean", c.text) for c in cases if not c.answers]
    bulk = preview_fixes(controls, invoke, *flags, *spec)
    return {"binary_sha256": sha(binary), "groups": groups, "rows": detail,
            "bulk_clean_changes": sorted(bulk["applied"])}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--orthos", type=Path, required=True)
    p.add_argument("--baseline", type=Path)
    p.add_argument("--morph-lexicon", type=Path, required=True)
    p.add_argument("--without-maps", action="store_true",
                   help="also run separately excluding exact token/phrase maps")
    a = p.parse_args()
    cases = load_cases()
    report = {"fixture_sha256": sha(FIXTURE)}
    for label, binary in (("candidate", a.orthos), ("baseline", a.baseline)):
        if binary is None:
            continue
        report[label] = {}
        for profile in ("chat", "strict"):
            report[label][profile] = run(binary, a.morph_lexicon, cases, profile, False)
            if a.without_maps:
                report[label][profile + "_without_maps"] = run(binary, a.morph_lexicon, cases, profile, True)
    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
