#!/usr/bin/env python3
"""Optional offline comparison for JSONL cases with id, text and corrected fields.

Run under a separate environment with ruspell==0.5.6. The primary score is
whether the emitted text matches the target, not whether any proposed span
contains a possible answer. No application runtime depends on this package.
"""
from __future__ import annotations

import argparse
from collections import Counter
import importlib.metadata
import json
from pathlib import Path


def run(path: Path, profile: str | None) -> dict:
    from ruspell import RuSpell

    version = importlib.metadata.version("ruspell")
    if version != "0.5.6":
        raise ValueError(f"Expected ruspell 0.5.6, found {version}.")
    spell = RuSpell(strict_version=True)
    rows = []
    groups: dict[str, Counter] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        case = json.loads(line)
        result = spell.check(case["text"], profile=profile, disable_layout=True)
        expected = case["corrected"]
        group = case.get("group", "all")
        changed = result.corrected != case["text"]
        findings = [
            {"position": c.pos, "length": c.len, "replacement": c.corrected,
             "candidates": list(c.candidates)}
            for c in result.corrections
        ]
        if expected == case["text"]:
            outcome = "changed_control" if changed else "quiet_control"
        elif result.corrected.casefold() == expected.casefold():
            outcome = "exact"
        else:
            outcome = "incorrect_change" if changed else "unchanged_error"
        groups.setdefault(group, Counter())[outcome] += 1
        rows.append({"id": case["id"], "group": group, "outcome": outcome,
                     "changed": changed, "result": result.corrected, "corrections": findings})
    return {"ruspell": version, "profile": profile or "default", "layout": False,
            "groups": groups, "rows": rows}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cases", type=Path)
    parser.add_argument("--profile", choices=("safe", "default"), default="safe")
    args = parser.parse_args()
    print(json.dumps(run(args.cases, None if args.profile == "default" else args.profile),
                     ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
