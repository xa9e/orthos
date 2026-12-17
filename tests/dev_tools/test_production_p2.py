import hashlib
import json
from collections import Counter
from pathlib import Path

import pytest

from scripts.eval import benchmark_indexed_lookup as bench
from scripts.eval.production_p2 import (
    Case, P2, PARTICLES, compare, load_cases, outcome, preview_fixes, score, variants,
)


def edit_type(typo, correct):
    if len(typo) != len(correct):
        long, short = sorted((typo, correct), key=len, reverse=True)
        assert any(long[:i] + long[i + 1:] == short for i in range(len(long)))
        return "extra" if long == typo else "missing"
    diffs = [i for i in range(len(typo)) if typo[i] != correct[i]]
    if len(diffs) == 1:
        return "substitute"
    left, right = diffs
    assert right == left + 1 and typo[left:right + 1] == correct[left:right + 1][::-1]
    return "transpose"


def test_primary_fixture_and_productive_particles_are_disjoint():
    cases = load_cases()
    groups = Counter(c.group for c in cases)
    assert groups == {
        "substitute": 16, "transpose": 16, "extra": 16, "missing": 16, "boundary": 24,
        "paired": 88, "clean": 24, "informal": 12, "ambiguous": 12, "protected": 16,
        "context": 8, "governed": 8, "paired_governed": 8, "alias": 6, "paired_alias": 6,
        "verb_li": 8, "soft_li": 8, "past_by": 8, "pred_li": 8, "paired_particles": 32,
        "lexical": 8, "protected_clitic": 8,
    }
    assert len({c.target.lower() for c in cases if c.group in P2 | PARTICLES}) == 120
    for case in cases:
        if case.group in P2:
            op = edit_type(case.target, case.replacement.replace(" ", ""))
            if case.group == "boundary":
                assert case.replacement.count(" ") == 1
            else:
                assert case.group == op
        if case.group in PARTICLES:
            joined = case.replacement.replace(" ", "")
            assert joined.endswith(("бы", "ли"))
            if case.group == "soft_li":
                assert joined.replace("шь", "ш") == case.target
            else:
                assert joined == case.target
    targets = [c for c in cases if c.target != "-"]
    assert [c.text for c in cases[-len(targets):]] == [
        c.text.replace(c.target, c.replacement) for c in targets
    ]
    replay = list(variants(cases))
    assert len(replay) == len({c.id for c in replay}) == 7 * 88
    assert sum(c.target == "-" for c in replay) == 5 * 88


def test_span_and_unique_replacement_are_both_required():
    case = Case("a", "boundary", "🕒 врядлм", "врядлм", "вряд ли")
    start, end = len("🕒 ".encode()), len(case.text.encode())
    ok = {"span": {"start": start, "end": end}, "replacement": "вряд ли", "rule_id": "a"}
    wrong = dict(ok, replacement="вряд")
    alert = {"span": ok["span"]}
    assert outcome(case, [ok]) == "exact"
    assert outcome(case, [alert]) == "alert_only"
    assert outcome(case, [ok, wrong]) == "competing"
    assert outcome(case, [wrong]) == "wrong"
    assert outcome(case, [dict(ok, span={"start": 0, "end": end})]) == "wrong"
    assert outcome(Case("x", "protected", case.text), [ok]) == "unexpected_edit"
    with pytest.raises(ValueError):
        outcome(case, [{"span": {"start": start + 1, "end": end}}])
    with pytest.raises(ValueError):
        outcome(case, [{"span": {"start": 0, "end": end + 1}}])

    def results(issues):
        return score([case], json.dumps({"version": 1, "id": "a", "issues": issues}))

    assert results([ok])["groups"]["p2_total"] == {"total": 1, "exact": 1}
    assert compare(results([ok]), results([]))["regressions"] == ["a"]
    assert compare(results([]), results([wrong]))["new_bad_edits"] == ["a"]
    assert compare(results([wrong]), results([ok]))["recovered"] == ["a"]
    with pytest.raises(ValueError):
        score([case], "")


def test_stream_reuses_identical_distinct_unknowns_in_full_bursts(tmp_path, monkeypatch):
    words = ["абвгдежз" + chr(i) for i in range(1072, 1104)]
    for i, word in enumerate(words[:4]):
        assert edit_type(bench.mutate(word, i), word) == (
            "transpose", "substitute", "missing", "extra")[i]
    words = [prefix + word for prefix in "абвгд" for word in words]
    known = bench.mutate(words[0], 0)
    cache = tmp_path / "stream"
    cache.with_suffix(".idx").touch()
    monkeypatch.setattr(bench, "full_index", lambda *_: (2, 3))
    monkeypatch.setattr(bench, "contains", lambda _, token, _n: token == known.encode())
    items = bench.oov_stream(cache, words + words)
    short = [doc.split()[1] for doc in items["short_oov"]]
    long = [word for doc in items["long_oov"] for word in doc.split()[1:]]
    assert short == long and len(set(short)) == len(short) == 128
    assert known not in short


def test_auto_probe_distinguishes_new_edits_from_corrected_multistage_output():
    cases = [Case("one", "substitute", "олгоритм", "олгоритм", "алгоритм"),
             Case("two", "clean", "это верно")]

    def digest(s):
        return hashlib.sha256(s.encode()).hexdigest()

    def preview(*args):
        assert args[0] == "fix-tree" and "--in-place" not in args
        return "\n".join(json.dumps({
            "path": str(f), "source_sha256": digest(f.read_text(encoding="utf-8")),
            "result_sha256": digest("алгоритм"), "written": False,
        }) for f in Path(args[-1]).glob("*.txt"))

    actual = preview_fixes(cases, preview)
    assert actual["unexpected"] == ["two"]
    previous = {"auto": {"applied": {"one": "earlier wrong fix"}}, "failures": {}}
    current = {"auto": actual, "failures": {}}
    assert compare(previous, current)["new_automatic_edits"] == ["two"]
    with pytest.raises(ValueError):
        preview_fixes(cases, lambda *_: "")
