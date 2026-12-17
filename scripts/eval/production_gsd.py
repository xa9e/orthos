#!/usr/bin/env python3
"""Out-of-repo UD Russian GSD r2.19 replay. No corpus text in report or repository.

Ryan McDonald, Vitaly Nikolaev and Olga Lyashevskaya, Russian GSD, wiki,
CC BY-SA 4.0: https://universaldependencies.org/treebanks/ru_gsd/index.html
https://raw.githubusercontent.com/UniversalDependencies/UD_Russian-GSD/r2.19/ru_gsd-ud-test.conllu

Run: python3 scripts/eval/production_gsd.py --gsd ru_gsd-ud-test.conllu
     --baseline /path/to/old --orthos /path/to/new --morph-lexicon /path/to/opencorpora.bincache

Original # text lines are a change audit, not guaranteed error-free prose.
The second slice deliberately corrupts one manually annotated token at a time;
multiple trials can share a source. Only reconstructing the original is exact.
Do not pool these counts with school examples or with real-world errors.
"""

from __future__ import annotations

import argparse
import json
from collections import Counter
from pathlib import Path

if __package__:
    from . import production_v8 as v8
else:
    import production_v8 as v8

SHA256 = "f0154fdc5a057de719bee82ae753bce2aba9ec99873d2aff4ae6c55310374c13"
# Change a nominative relative's number or gender without changing case.
NOM = {"который": "которая", "которая": "который",
       "которые": "которая", "которое": "который"}


def mutations(rows):
    for idx, token in rows.items():
        form = token[1]
        features = set(token[5].split("|"))
        if (token[3] == "VERB" and {"Variant=Short", "VerbForm=Part", "Voice=Pass"} <= features
                and form.endswith(("но", "на", "ны")) and not form[:-2].endswith("н")):
            yield idx, "passive_nn", form[:-1] + "н" + form[-1]
        if token[2] != "который" or token[7] not in {"nsubj", "nsubj:pass", "obl"}:
            continue
        head = rows[token[6]]
        if head[7] != "acl:relcl":
            continue
        antecedent = rows[head[6]]
        if antecedent[3] not in {"NOUN", "PROPN"}:
            continue
        expected = {f for f in features if f.startswith(("Gender=", "Number="))}
        if not expected or not expected <= set(antecedent[5].split("|")):
            continue
        if token[7].startswith("nsubj") and "Case=Nom" in features and form in NOM:
            yield idx, "relative_subject", NOM[form]
        elif token[7] == "obl":
            prep = rows.get(str(int(idx) - 1))
            if (prep and prep[3] == "ADP" and prep[6] == idx and prep[7] == "case"
                    and prep[1] in {"в", "из", "для", "о", "с"}):
                # Feminine nominative is never licensed by these prepositions.
                # Masculine singular/plural use dative except after с (+Instr).
                if "Gender=Fem" in features:
                    yield idx, "relative_preposition", "которая"
                elif "Number=Plur" in features and prep[1] != "с":
                    yield idx, "relative_preposition", "которым"
                elif "Number=Sing" in features:
                    yield idx, "relative_preposition", "которому"


def load_cases(path):
    if v8.school.sha(path) != SHA256:
        raise ValueError("Expected the pinned Russian GSD test file; see module docstring")
    original, injected = [], []
    for block in path.read_text(encoding="utf-8").strip().split("\n\n"):
        lines = block.splitlines()
        cid, = [s.removeprefix("# sent_id = ") for s in lines if s.startswith("# sent_id = ")]
        text, = [s.removeprefix("# text = ") for s in lines if s.startswith("# text = ")]
        rows = {r[0]: r for r in (s.split("\t") for s in lines) if r[0].isdigit()}
        original.append(v8.school.Item(cid, "ud", "original", "gsd", text, None, None, (), "original"))
        for idx, group, bad in mutations(rows):
            word = rows[idx][1]
            if text.count(word) != 1:
                continue
            start = text.index(word)
            trial = text[:start] + bad + text[start + len(word):]
            injected.append(v8.school.Item(cid + "-" + idx, "ud", group, "gsd", trial, start,
                                            start + len(bad), (word,), "synthetic"))
    cases = injected + original
    if (len(original) != 601 or len({c.id for c in cases}) != len(cases)
            or len({c.text for c in cases}) != len(cases)
            or Counter(c.topic for c in injected) != {"passive_nn": 56, "relative_subject": 21,
                                                       "relative_preposition": 8}):
        raise ValueError("Unexpected GSD split")
    return cases


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for arg in ("orthos", "baseline", "morph-lexicon", "gsd"):
        cli.add_argument("--" + arg, required=True, type=Path)
    args = cli.parse_args()
    cases = load_cases(args.gsd)
    modes = ("chat", "strict")
    report = {"source_sha256": SHA256, "trials": Counter(c.topic for c in cases),
              "injected_source_count": len({c.id.rsplit("-", 1)[0] for c in cases if c.answers})}
    runs = {}
    for label, binary in (("baseline", args.baseline), ("candidate", args.orthos)):
        run = v8.run(binary, args.morph_lexicon, {"gsd": cases}, modes)
        runs[label] = run.pop("gsd")
        report[label] = run
        for profile, data in runs[label].items():
            groups = data["groups"]
            # The originals are not clean references. Report observation counts.
            report[label][profile] = {
                "original": {"total": groups["clean/all"]["total"],
                             "quiet": groups["clean/all"]["quiet"],
                             "bulk_changed": groups["clean/all"]["bulk_unexpected"]},
                "injected": {key.removeprefix("error/"): g for key, g in groups.items()
                             if key.startswith("error/") and "kind/" not in key}}
    if report["baseline"]["morphology"] != report["candidate"]["morphology"]:
        raise ValueError("Morphology differs across A/B runs")
    report["comparison"] = {}
    for profile in modes:
        changes = v8.compare(runs["baseline"][profile], runs["candidate"][profile])
        for cid in changes.pop("new_clean_signal", ()):
            was_quiet = runs["baseline"][profile]["rows"][cid]["result"] == "quiet"
            key = "new_signal_on_original" if was_quiet else "changed_signal_on_original"
            changes.setdefault(key, []).append(cid)
        report["comparison"][profile] = changes
    print(json.dumps(report, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
