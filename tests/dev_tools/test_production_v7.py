import json
from collections import Counter

import pytest

from scripts.eval.production_ne import Case
from scripts.eval.production_v7 import (
    compare, edit, legacy, score, social_case, social_cases, synthetic,
)


def test_natural_extraction_is_directional_and_excludes_other_differences(tmp_path):
    assert social_case(1, "Поставь будльник", "Поставь будильник") == Case(
        "ru-1", "social.missing", "Поставь будльник", "будльник", "будильник")
    assert social_case(2, "даай", "давай").group == "social.missing"
    assert social_case(3, "усппели", "успели").group == "social.repeat"
    assert social_case(4, "успрели", "успели").group == "social.extra"
    assert social_case(5, "усплеи", "успели").group == "social.transpose"
    assert social_case(6, "нормально", "нормально").group == "social.unchanged"
    for before, after in (("пойуд", "пойду!"), ("над домм", "под домом"),
                          ("что то", "что-то"), ("ооо ооо", "оо ооо"), ("ы", "й")):
        assert social_case(7, before, after) is None
    path = tmp_path / "test.json"
    path.write_text("{}\n", encoding="utf-8")
    with pytest.raises(ValueError):
        list(social_cases(path))


def test_synthetic_panel_and_historical_split_preserve_denominators():
    cases = list(synthetic())
    assert len(cases) == len({c.id for c in cases}) == 200
    assert Counter(c.group for c in cases) == {
        "synthetic." + k: 8 if k == "expressive" else 32
        for k in ("missing", "extra", "transpose", "repeat", "code", "clean", "expressive")
    }
    clean = {c.text for c in cases if c.group == "synthetic.clean"}
    for c in cases:
        if c.target != "-":
            assert edit(c.target, c.replacement) == c.group.split(".")[1]
            assert c.text.replace(c.target, c.replacement) in clean
    old = list(legacy())
    assert Counter(c.group for c in old) == {"p2.repeat": 18, "p2.remaining": 70}
    assert {c.id for c in old if c.group == "p2.repeat" and c.id.startswith("p2-b")} == {
        "p2-b04", "p2-b14", "p2-b15", "p2-b16"}


def test_compare_counts_exact_span_collateral_alerts_and_independent_edits():
    cases = [Case("c", "social.missing", "🙂 даай", "даай", "давай")]
    labels = {"c": "several_index_surfaces"}
    correct = {"span": {"start": 5, "end": 13}, "replacement": "давай", "rule_id": "r"}
    collapse = dict(correct, replacement="дай")
    other = {"span": {"start": 0, "end": 4}, "rule_id": "other"}

    def run(*issues):
        return score(cases, json.dumps({"version": 1, "id": "c", "issues": issues}), labels)

    assert run(correct)["groups"]["social.missing"]["exact"] == 1
    assert run(other)["groups"]["social.missing"]["off_target"] == 1
    assert run(other, correct)["groups"]["social.missing"]["competing"] == 1
    assert not run(other, correct)["miss_inventory"]
    assert run(collapse)["repetition_deletions"] == {"social.missing": 1}
    assert run(collapse)["miss_inventory"]["social.missing"]["several_index_surfaces"] == 1
    assert not compare(cases, run(other), run(other, correct))
    assert compare(cases, run(other, correct), run(other))["lost_pass"] == ["c"]
    assert compare(cases, run(correct), run(collapse))["new_nonexact_alert"] == ["c"]
    review = dict(collapse, rule_id="review")
    assert compare(cases, run(collapse), run(review)) == {"rule_changed_same_offer": ["c"]}
    assert compare(cases, run(collapse), run(correct))["recovered"] == ["c"]
    before, after = run(), run()
    for row, digest in ((before, "old"), (after, "new")):
        row["auto"] = {"applied": {"c": digest}}
    assert compare(cases, before, after)["new_or_changed_auto"] == ["c"]


def test_malformed_missing_and_duplicate_jsonl_responses_cannot_score_as_quiet():
    cases = [Case("c", "synthetic.code", "буквы")]
    valid = json.dumps({"version": 1, "id": "c", "issues": []}) + "\n"
    for output in ("", valid * 2, valid.replace('"c"', '"x"')):
        with pytest.raises(ValueError):
            score(cases, output, {})
