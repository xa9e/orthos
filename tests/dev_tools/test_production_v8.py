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
