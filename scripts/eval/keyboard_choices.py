"""Verify ambiguous manual alternatives without promoting either to a single hit."""

from collections import Counter, defaultdict
from pathlib import Path

if __package__:
    from . import production_p2 as p2
    from .benchmark_indexed_lookup import contains, full_index
    from .keyboard_sample import NEAR
else:
    import production_p2 as p2
    from benchmark_indexed_lookup import contains, full_index
    from keyboard_sample import NEAR


CHOICES = {"valid_pair", "includes_expected"}
EXAMPLE = {"натираемого", "набираемого"}


def normalized(issue):
    # Only this conflict kind carries mutually exclusive spelling choices.
    # Never interpret an arbitrary grammar proof's "expected" as suggestions.
    proof = issue.get("proof") or {}
    conflict = proof.get("conflict") or {}
    if conflict.get("kind") != "keyboard_neighbor_choices":
        return issue
    if (proof.get("kind") != "lexical_conflict" or
            conflict.get("span") != issue.get("span") or
            issue.get("replacement") is not None or not conflict.get("expected")):
        raise ValueError("invalid manual keyboard proof")
    return {**issue, "alternatives": conflict["expected"]}


def choice_outcome(case, issues, known):
    """A choice must be one diagnostic, same exact byte range, and two distinct words."""
    if not any(issue.get("alternatives") for issue in issues):
        return p2.outcome(case, issues)
    if case.target == "-" and case.group != "ambiguous":
        return "unexpected_edit"
    target = case.text if case.group == "ambiguous" else case.target
    if len(issues) != 1 or issues[0].get("replacement") is not None:
        return "wrong"
    left, right = p2.byte_span(case.id, case.text.encode(), issues[0])
    start = case.text.encode().index(target.encode())
    if (left, right) != (start, start + len(target.encode())):
        return "wrong"
    options = issues[0]["alternatives"]
    if (not isinstance(options, list) or len(options) != 2 or
            not all(isinstance(s, str) for s in options) or len(set(options)) != 2):
        return "wrong"
    if target == "наьираемого" and set(options) != EXAMPLE:
        return "wrong"
    positions = set()
    for word in options:
        if len(word) != len(target) or not known(word):
            return "wrong"
        edits = [(i, source, dest) for i, (source, dest) in enumerate(zip(target, word))
                 if source != dest]
        if len(edits) != 1:
            return "wrong"
        [(index, a, b)] = edits
        if (a.isupper() != b.isupper() or
                not any(b.lower() in NEAR.get(a.lower(), {}).get(tier, ())
                        for tier in ("direct", "diag"))):
            return "wrong"
        positions.add(index)
    if len(positions) != 1:
        return "wrong"
    if case.group == "ambiguous":
        return "valid_pair"
    return "includes_expected" if case.replacement in options else "other_pair"


def score_choices(cases, output, cache):
    rows = p2.decode_issues(cases, output)
    groups = defaultdict(Counter)
    pairs, failures = {}, {}
    with Path(str(cache) + ".idx").open("rb") as idx:
        buckets, _ = full_index(idx, cache)

        def known(word):
            return contains(idx, word.lower().replace("ё", "е").encode(), buckets)

        for case in cases:
            issues = [normalized(i) for i in rows[case.id]]
            result = choice_outcome(case, issues, known)
            groups[case.group].update(["total", result])
            if result in CHOICES:
                pairs[case.id] = issues[0]["alternatives"]
            elif result not in p2.PASS:
                failures[case.id] = {
                    "input": case.text, "expected": case.replacement, "outcome": result,
                    "issues": [{k: i.get(k) for k in ("span", "replacement", "rule_id", "alternatives")}
                               for i in issues],
                }
    return {"groups": groups, "failures": failures, "pairs": pairs}
