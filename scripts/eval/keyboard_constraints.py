#!/usr/bin/env python3
"""Counterfactual CSP probe on real OC readings, not a production parser.

The roles and error site in each two-word fragment are GIVEN. Compare
adjacency alone with adjacency plus support from one relation. The test
makes no claim that a checker should suggest edits to these short words.
"""
from __future__ import annotations

import argparse
import json
import subprocess
from itertools import product
from pathlib import Path

if __package__:
    from .keyboard_ambiguity import contains, full_index, inventory
else:
    from keyboard_ambiguity import contains, full_index, inventory


VERBS = ("пишкт", "плачкт", "прячкт", "вяжкт", "шепчкт", "режкт", "пляшкт", "стонкт")
MODIFIER = "наьираемого"
SUBJECTS = ("он", "они", "ты")
NOUNS = ("текста", "сыра")


def read_forms(binary, cache, words):
    # Use isolated words. The experiment supplies its own edges and must not
    # import decisions from a surrounding, artificially concatenated sentence.
    output = subprocess.check_output(
        [binary, "debug", "--profile", "chat", "--no-config", "--require-production",
         "--require-indexes", "--require-release", "morph-cache-v2",
         "--morph-lexicon", cache, "--no-curated-morph-supplement"],
        encoding="utf-8", input="\n\n".join(sorted(words)),
    )
    items = json.loads(output)["debug"]["analysis"]["morphology"]
    forms = {x["token"]: [r for r in x["analyses"] if r["source_id"] == "opencorpora"]
             for x in items}
    if set(forms) != words or not all(forms.values()):
        raise ValueError("missing OC readings, cannot run probe")
    return forms


def support(forms, neighbour, candidates, left_pos, right_pos, attributes):
    """Require one whole compatible pair, never a union of feature values."""
    keep = []
    for candidate in candidates:
        readings = product(forms[neighbour], forms[candidate])
        if any(
            x["pos"] == left_pos and y["pos"] == right_pos
            and all(x["features"][key] is not None
                    and x["features"][key] == y["features"][key] for key in attributes)
            for x, y in readings
        ):
            keep.append(candidate)
    # No support is a negative result about this proof, not a license to
    # remove the last reading, or to change an unrelated word.
    return keep


def probe(binary, cache):
    with Path(str(cache) + ".idx").open("rb") as index:
        buckets, _ = full_index(index, cache)

        def known(word):
            return contains(index, word.encode(), buckets)

        domains = {}
        for word in (*VERBS, MODIFIER):
            choices = inventory(word, known).get("direct", [])
            if known(word) or len(choices) != 2:
                raise ValueError(f"expected a nonword with two direct neighbours: {word}")
            domains[word] = choices
    words = set(SUBJECTS + NOUNS).union(*domains.values())
    forms = read_forms(binary, cache, words)
    trials = {}
    for typo, subject in product(VERBS, SUBJECTS):
        candidates = domains[typo]
        result = support(forms, subject, candidates, "Pronoun", "Verb", ("person", "number"))
        reference = {"он": ["е"], "они": ["у"], "ты": []}[subject]
        expected = [typo[:-2] + vowel + "т" for vowel in reference]
        if result != expected:
            raise ValueError(f"{subject} {typo}: got {result}, expected {expected}")
        trials[subject + " " + typo] = {"direct": candidates, "supported": result}
    for noun in NOUNS:
        candidates = domains[MODIFIER]
        result = support(forms, noun, candidates, "Noun", "Participle", ("case", "gender", "number"))
        if set(result) != {"натираемого", "набираемого"}:
            raise ValueError(f"{noun}: expected two readings, got {result}")
        trials[MODIFIER + " " + noun] = {"direct": candidates, "supported": result}
    return {"support_counts": {n: sum(len(t["supported"]) == n for t in trials.values())
                               for n in range(3)}, "trials": trials}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--orthos", required=True)
    cli.add_argument("--morph-lexicon", required=True, type=Path)
    args = cli.parse_args()
    print(json.dumps(probe(args.orthos, args.morph_lexicon), ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
