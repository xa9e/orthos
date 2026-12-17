from collections import Counter

from scripts.eval.keyboard_sample import Case, KEYS, NEAR, checked_phrases, distance
from scripts.eval.production_keyboard import changes, summarize


def test_keyboard_holdout_has_fixed_paired_controls_and_key_geometry():
    rows = checked_phrases()
    assert Counter(r.group for r in rows) == {
        "short": 6, "direct": 24, "diag": 14, "ending": 20, "particle": 8,
        "ambiguous": 16, "informal": 16, "known": 16, "partial": 16,
    }
    assert len({r.target for r in rows if r.target != "-"}) == 72
    assert "ё" not in KEYS
    assert distance("б", "ь") == "direct" and distance("и", "т") == "direct"
    assert distance("ь", "о") == "diag" and distance("е", "и") == "far"
    for c, data in NEAR.items():
        assert data["direct"] and data["diag"]
        for kind, adjacent in data.items():
            assert all(c in NEAR[a][kind] for a in adjacent)
        assert set(data["far"]).isdisjoint(data["direct"] + data["diag"])


def test_new_adjacency_answers_count_spans_and_not_legacy_alerts():
    typo = "near_short_end"
    cases = [Case(str(n), typo, "поищт", "поищт", "поищи") for n in range(5)]
    cases.extend([Case("a", "dictionary", "купить"), Case("b", "known", "дружба")])
    miss, wrong, old = ({"outcome": kind} for kind in ("miss", "wrong", "unexpected_edit"))
    before = {"failures": {"0": miss, "1": miss, "2": wrong, "4": wrong, "a": old}}
    after = {"failures": {"1": wrong, "2": wrong, "3": miss, "b": old}}
    got = changes(before, after, cases)
    assert got["adjacent"] == got[typo] == {
        "exact": 2, "wrong": 1, "now_abstaining": 1,
        "unique_hit_fraction_of_proposals": 0.66667,
    }
    assert got["dictionary"]["now_quiet"] == got["known"]["new_alert"] == 1
    report = {"groups": {typo: {"total": 5, "exact": 2, "miss": 1, "wrong": 2}}}
    assert summarize(report, True)["adjacent"]["unique_hit_fraction_of_proposals"] == 0.5


def test_nearby_pair_is_not_a_unique_edit_or_a_free_pass_for_bad_controls():
    from scripts.eval.keyboard_choices import choice_outcome
    case = Case("k01", "direct", "👋 наьираемого текста", "наьираемого", "набираемого")
    start = len("👋 ".encode())
    span = {"start": start, "end": start + len(case.target.encode())}
    pair = {"span": span, "alternatives": ["натираемого", "набираемого"]}
    known = set(pair["alternatives"]).__contains__
    assert choice_outcome(case, [pair], known) == "includes_expected"
    assert choice_outcome(case, [pair, pair], known) == "wrong"
    assert choice_outcome(case, [pair], lambda w: False) == "wrong"
    for variant in (dict(pair, replacement=case.replacement),
                    dict(pair, alternatives=[case.replacement] * 2),
                    dict(pair, alternatives=["набираемого", "торжество"]),
                    dict(pair, span={"start": 0, "end": 4})):
        assert choice_outcome(case, [variant], known) == "wrong"
    literal = Case("code", "protected", case.text)
    assert choice_outcome(literal, [pair], known) == "unexpected_edit"
    ambiguous = Case("q", "ambiguous", "бываеи")
    options = {"span": {"start": 0, "end": 12}, "alternatives": ["бывает", "бываем"]}
    assert choice_outcome(ambiguous, [options], lambda w: True) == "valid_pair"
    options["alternatives"] = ["бывает", "бывапи"]  # second edit changes another location
    assert choice_outcome(ambiguous, [options], lambda w: True) == "wrong"


def test_only_matching_keyboard_proof_is_a_choice():
    import pytest
    from scripts.eval.keyboard_choices import normalized
    span = {"start": 4, "end": 26}
    options = ["натираемого", "набираемого"]
    conflict = {"span": span, "kind": "keyboard_neighbor_choices", "expected": options}
    proof = {"kind": "lexical_conflict", "conflict": conflict}
    issue = {"span": span, "proof": proof, "replacement": None}
    assert normalized(issue)["alternatives"] == options
    assert "alternatives" not in issue
    other = dict(issue, proof=dict(proof, conflict=dict(conflict, kind="productive_spelling_edit")))
    assert "alternatives" not in normalized(other)
    with pytest.raises(ValueError):
        normalized(dict(issue, replacement=options[0]))
    with pytest.raises(ValueError):
        normalized(dict(issue, span={"start": 0, "end": 26}))
