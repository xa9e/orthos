import json
from collections import Counter

import pytest

from scripts.eval import production_v8 as v8


def test_frozen_suites_do_not_share_examples():
    holdout = v8.school.load_cases(v8.FIXTURE)
    previous = v8.school.load_cases()
    assert v8.school.sha(v8.FIXTURE) == "e85a7c6103b2ffe40f66e18eaed9d993c244df9bfd24fb0b83797f6e76e2cbcb"
    assert Counter(c.kind for c in holdout) == {"paired": 75, "adapted": 64, "contrast": 64}
    assert not {c.text for c in previous}.intersection(c.text for c in holdout)
    assert {s for c in holdout for s in c.corrected} == {c.text for c in holdout if c.kind == "paired"}
    assert Counter(bool(c.answers) for c in previous) == {True: 90, False: 122}


def subject():
    return next(c for c in v8.school.load_cases(v8.FIXTURE) if c.id == "gp01")


def issue(c, token, replacement, *, rule="ru.grammar.example"):
    left = c.text.encode().index(token.encode())
    return {"rule_id": rule, "span": {"start": left, "end": left + len(token.encode())},
            "replacement": replacement}


def one(c, *issues, auto=None):
    return v8.score([c], {c.id: list(issues)}, {c.id: auto})


def test_narrow_and_alternate_fixes_match_whole_sentence_including_bulk():
    c = subject()
    for token, replacement, gold in zip(("за ", "оплатили", "оплатили"),
                                        ("", "заплатили", "уплатили"), c.corrected):
        got = v8.evaluate(c, [issue(c, token, replacement)], v8.digest(gold))
        assert got["result"] == got["bulk"] == "exact"
    with pytest.raises(UnicodeDecodeError):
        v8.evaluate(c, [{"span": {"start": 1, "end": 2}, "rule_id": "ru.punctuation.x"}], None)


def test_alert_is_not_an_edit_and_collateral_is_independent():
    c = subject()
    generic = issue(c, "оплатили", None)
    exact = issue(c, "за ", "")
    other = issue(c, "кассе", "касса")
    competing = issue(c, "оплатили", "подписали")
    punct = issue(c, ".", "!", rule="ru.punctuation.example")
    assert v8.evaluate(c, [generic], None)["result"] == "target_alert_only"
    assert v8.evaluate(c, [exact, punct], None)["result"] == "exact"
    assert v8.evaluate(c, [exact, other], None)["result"] == "exact_with_other"
    stats = one(c, generic, exact, competing, other)["groups"]["error/all"]
    assert stats["exact_with_other"] == stats["with_collateral"] == 1
    assert stats["with_wrong_offer"] == stats["with_target_warning"] == 1
    assert stats["bulk_unchanged"] == 1
    before = one(c, exact)
    after = one(c, generic, exact, competing, other)
    assert set(v8.compare(before, json.loads(json.dumps(after)))) == {
        "lost_exact", "new_wrong_offer", "new_collateral", "new_target_warning"}


def test_side_effect_gates_are_per_id_and_ignore_rule_renaming():
    c = next(c for c in v8.school.load_cases(v8.FIXTURE) if c.kind == "paired")
    alert = issue(c, c.text, None)
    edit = issue(c, c.text, "А")
    renamed = dict(edit, rule_id="ru.grammar.replaced")
    assert v8.compare(one(c), one(c, alert)) == {"new_clean_signal": [c.id]}
    assert v8.compare(one(c, edit), one(c, renamed)) == {}
    assert v8.compare(one(c, edit), one(c, edit, edit)) == {"new_clean_signal": [c.id]}
    assert v8.compare(one(c, edit), one(c)) == {"restored_quiet": [c.id]}
    damaged = one(c, auto=v8.digest("А"))
    assert damaged["rows"][c.id]["bulk"] == "unexpected"
    assert "new_or_changed_auto" in v8.compare(one(c), damaged)


def test_new_auto_authority_is_distinct_from_removing_an_existing_error():
    c = subject()
    exact = issue(c, "за ", "")
    right, wrong = v8.digest(c.corrected[0]), v8.digest("wrong")
    assert v8.compare(one(c, exact, auto=wrong), one(c, exact, auto=right)) == {
        "repaired_auto": [c.id]}
    exact["proof"] = {"facts": [{"key": "edit_policy", "value": "review_only"}]}
    assert set(v8.compare(one(c, exact), one(c, exact, auto=right))) == {
        "new_or_changed_auto", "review_only_applied"}
    assert "new_wrong_offer" in v8.compare(one(c), one(c, dict(
        issue(c, "оплатили", None), alternatives=["неверно", "тоже неверно"])))


def test_v9_contrasts_frozen_separately_from_the_two_earlier_suites(monkeypatch):
    assert set(v8.load_suites(False)[1]) == {"school", "holdout"}
    paths, suites = v8.load_suites(True)
    cases = suites["v9"]
    assert v8.school.sha(paths["v9"]) == "44160f7d9737c1e4de4ca292ad954ab3ff922f4d2a86cd0cc9e291f26c5515fc"
    assert Counter(c.kind for c in cases) == {"paired": 84, "adapted": 80, "contrast": 80}
    assert {s for c in cases for s in c.corrected} == {c.text for c in cases if c.kind == "paired"}
    monkeypatch.setattr(v8, "V9_FIXTURE", v8.FIXTURE)
    with pytest.raises(ValueError, match="Overlapping"):
        v8.load_suites(True)


def test_pair_check_requires_every_answer_to_remain_quiet_and_unmodified():
    source = subject()
    controls = [c for c in v8.school.load_cases(v8.FIXTURE) if c.text in source.corrected]
    assert len(controls) > 1
    cases = [source, *controls]
    issues = {c.id: [] for c in cases}
    issues[source.id] = [issue(source, "за ", "")]
    rows = v8.score(cases, issues, {})["rows"]
    assert v8.paired_results(cases, rows) == {"total": 1, "exact": 1, "safe_exact": 1, "unsafe": {}}

    last = controls[-1]
    issues[last.id] = [issue(last, last.text, None)]
    rows = v8.score(cases, issues, {source.id: v8.digest("wrong"), last.id: v8.digest("also wrong")})["rows"]
    stats = v8.paired_results(cases, rows)
    assert stats["exact"] == 1 and stats["safe_exact"] == 0
    assert stats["unsafe"] == {source.id: ["bulk_on_answer", "signal_on_answer", "unexpected_bulk_on_source"]}


def test_informal_replay_keeps_every_id_answer_and_question_mark():
    original = v8.load_suites(True)[1]
    transformed = v8.load_suites(True, chat_style=True)[1]
    for name, cases in transformed.items():
        assert [c.id for c in cases] == [c.id for c in original[name]]
        assert {t for c in cases for t in c.corrected} == {c.text for c in cases if c.kind == "paired"}
        for before, after in zip(original[name], cases):
            assert after.text == before.text[0].lower() + before.text[1:].removesuffix(".")
            if after.answers:
                token = before.text[before.start:before.end]
                expected = token if before.start else token[0].lower() + token[1:]
                assert after.text[after.start:after.end] == expected


def test_v10_blind_contrasts_frozen_and_nonoverlapping_in_both_styles(monkeypatch):
    paths, suites = v8.load_suites(False, with_v10=True)
    assert list(suites) == ["school", "holdout", "v9", "v10"]
    assert v8.school.sha(paths["v10"]) == "47aae469a6aa36aee48d74ee96c6dc3d9932db6dd724793afd25e83d9dc03395"
    informal = v8.load_suites(True, with_v10=True, chat_style=True)[1]["v10"]
    assert informal == [v8.as_message(c) for c in suites["v10"]]
    for cases in (suites["v10"], informal):
        assert Counter(c.kind for c in cases) == {"paired": 100, "adapted": 100, "contrast": 120}
        assert {s for c in cases for s in c.corrected} == {c.text for c in cases if c.kind == "paired"}
        assert all(len(c.text.split()) >= 8 for c in cases if c.answers and c.topic.startswith("relative_"))
    monkeypatch.setattr(v8, "V10_FIXTURE", v8.V9_FIXTURE)
    with pytest.raises(ValueError, match="Overlapping"):
        v8.load_suites(False, with_v10=True)


def test_v10_counts_silent_controls_separately_from_safe_exact():
    cases = v8.school.load_cases(v8.V10_FIXTURE)
    rows = v8.score(cases, {c.id: [] for c in cases}, {})["rows"]
    source = next(c for c in cases if c.topic == "purpose_infinitive" and c.answers)
    answer = next(c for c in cases if c.text in source.corrected)
    rows[source.id] = v8.evaluate(source, [issue(source, "что бы", "чтобы")], None)
    rows[answer.id] = v8.evaluate(answer, [], v8.digest("wrong"))
    counts = v8.family_results(cases, rows)
    assert {k: (g["paired"]["total"], g["clean"]["total"]) for k, g in counts.items()} == {
        "chtoby": (24, 56), "relative": (56, 112), "roles": (20, 52)}
    assert counts["chtoby"]["paired"]["exact"] == 1
    assert counts["chtoby"]["paired"]["safe_exact"] == 0
    assert counts["chtoby"]["clean"] == {"total": 56, "quiet": 56, "bulk_changed": 1}


def test_v10_detects_same_size_index_changes(tmp_path):
    for file in ("cache", "cache.idx", "cache.lidx"):
        (tmp_path / file).write_text("x", encoding="utf-8")
    before = v8.morph_hashes(tmp_path / "cache")
    assert before == {k: v8.digest("x") for k in ("lexicon", "index", "lemma_index")}
    (tmp_path / "cache.lidx").write_text("y", encoding="utf-8")
    assert v8.morph_hashes(tmp_path / "cache") == dict(before, lemma_index=v8.digest("y"))


def test_v11_fronted_purpose_has_paired_and_pronoun_controls():
    paths, formal = v8.load_suites(False, with_v11=True)
    _, chat = v8.load_suites(False, with_v11=True, chat_style=True)
    assert list(formal) == ["school", "holdout", "v9", "v10", "v11"]
    assert paths["v11"] == v8.V11_FIXTURE
    assert Counter(c.kind for c in formal["v11"]) == {
        "adapted": 20, "paired": 20, "contrast": 20,
    }
    for source, message in zip(formal["v11"], chat["v11"], strict=True):
        assert message == v8.as_message(source)
        if source.answers:
            assert source.answers == ("Чтобы",)
            assert message.answers == ("чтобы",)
        else:
            assert message.text.endswith("?") == source.text.endswith("?")
