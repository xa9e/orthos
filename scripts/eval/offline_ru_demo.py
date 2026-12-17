#!/usr/bin/env python3
"""Compare exact targeted suggestions locally on a small, curated Russian chat set."""
from __future__ import annotations

import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
CASES = ROOT / "testdata" / "fixtures" / "demo" / "offline-ru.jsonl"
LT_FORMATTING = {"UPPERCASE_SENTENCE_START", "PUNCTUATION_PARAGRAPH_END"}


def invoke(args, text=None):
    return subprocess.run(args, input=text, text=True, encoding="utf-8", check=True,
                          capture_output=True).stdout


def char_offset(text, offset, encoding):
    return len(text.encode(encoding)[:offset].decode(encoding))


def orthos_results(binary, cases, morph_lexicon=None):
    requests = "".join(json.dumps({"version": 1, "id": x["id"], "text": x["text"]},
                                   ensure_ascii=False) + "\n" for x in cases)
    args = [binary, "check-jsonl", "--no-config", "--profile", "chat",
            "--require-production", "--require-indexes"]
    if morph_lexicon is not None:
        args.extend(["--morph-lexicon", str(morph_lexicon)])
    out = invoke(args, requests)
    rows = {r["id"]: r["issues"] for r in map(json.loads, out.splitlines())}
    return [
        [(char_offset(x["text"], i["span"]["start"], "utf-8"),
          char_offset(x["text"], i["span"]["end"], "utf-8"), i["rule_id"],
          [i["replacement"]] if i.get("replacement") is not None else [])
         for i in rows[x["id"]]] for x in cases
    ]


def languagetool_results(java, jar, cases):
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "example.txt"
        for x in cases:
            path.write_text(x["text"] + "\n", encoding="utf-8")
            result = json.loads(invoke([java, "-Xmx384m", "-jar", jar, "-l", "ru",
                                       "-c", "utf-8", "--json", str(path)]))
            matches = []
            for i in result["matches"]:
                # Java's offsets and lengths are UTF-16 code units.
                start = char_offset(x["text"], 2 * i["offset"], "utf-16-le")
                end = char_offset(x["text"], 2 * (i["offset"] + i["length"]), "utf-16-le")
                matches.append((start, end, i["rule"]["id"],
                                [r["value"] for r in i["replacements"]]))
            results.append(matches)
    return results, result["software"]["version"]


def hunspell_results(binary, dictionary, cases):
    args = [binary, "-a", "-i", "UTF-8", "-d", dictionary]
    results = []
    for x in cases:
        lines = invoke(args, x["text"] + "\n").splitlines()[1:]
        matches = []
        for line in lines:
            if hit := re.fullmatch(r"[&?] (\S+) \d+ (\d+): ?(.*)", line):
                word, pos, candidates = hit.groups()
            elif hit := re.fullmatch(r"# (\S+) (\d+)", line):
                word, pos = hit.groups()
                candidates = ""
            else:
                continue
            start = int(pos)
            if x["text"][start:start + len(word)] != word:
                raise ValueError(f"Hunspell offset mismatch for {x['id']}: {line}")
            matches.append((start, start + len(word), "dictionary",
                            candidates.split(", ") if candidates else []))
        results.append(matches)
    return results


def summarize(sample, matches):
    if not sample["target"]:
        return "flagged" if matches else "quiet"
    text, target = sample["text"], sample["target"]
    start = text.index(target)
    end = start + len(target)
    corrected = (text[:start] + sample["expected"] + text[end:]).casefold()
    touching = [m for m in matches if m[0] < end and start < m[1] and m[2] not in LT_FORMATTING]
    for left, right, _, candidates in touching:
        if any((text[:left] + proposal + text[right:]).casefold() == corrected
               for proposal in candidates):
            return "exact"
    return "flagged_only" if touching else "missed"


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", default="orthos")
    cli.add_argument("--morph-lexicon", type=Path, help="full OpenCorpora RLM2 cache with indexes")
    cli.add_argument("--java", default="java")
    cli.add_argument("--languagetool-jar", required=True)
    cli.add_argument("--hunspell", default="hunspell")
    cli.add_argument("--hunspell-dict", required=True, help="ru_RU or an absolute .dic path without extension")
    args = cli.parse_args()
    cases = [json.loads(line) for line in CASES.read_text(encoding="utf-8").splitlines()]
    orthos_matches = orthos_results(args.orthos, cases, args.morph_lexicon)
    lt, version = languagetool_results(args.java, args.languagetool_jar, cases)
    findings = {
        "Orthos": orthos_matches,
        "LanguageTool": lt,
        "Hunspell": hunspell_results(args.hunspell, args.hunspell_dict, cases),
    }
    rows = [
        {**sample, "tools": {
            name: {"outcome": summarize(sample, matches[i]), "matches": matches[i]}
            for name, matches in findings.items()
        }}
        for i, sample in enumerate(cases)
    ]
    print(json.dumps({
        "versions": {"Orthos": invoke([args.orthos, "--version"]).strip(),
                     "LanguageTool": version, "Hunspell": invoke([args.hunspell, "-v"]).splitlines()[0]},
        "totals": {name: Counter(r["tools"][name]["outcome"] for r in rows) for name in findings},
        "rows": rows,
    }, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
