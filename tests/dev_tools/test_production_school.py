from dataclasses import replace

from scripts.eval.production_school import assess, load_cases


def issue(start, end, replacement):
    return {"span": {"start": start, "end": end}, "replacement": replacement}


def test_all_grades_and_actual_textbook_excerpt_separated_from_adaptations():
    cases = load_cases()
    positive = [c for c in cases if c.answers]
    assert {c.band for c in positive} == {"5-7", "8-9", "10-11"}
    assert len([c for c in positive if c.kind == "excerpt"]) == 6
    assert all(c.source == "rozental-2001" for c in positive if c.kind == "excerpt")
    assert len([c for c in cases if c.kind == "paired"]) == sum(len(c.answers) for c in positive)
    assert len([c for c in cases if c.kind == "contrast"]) >= 20


def test_competing_diagnostic_is_not_a_clean_success_and_spans_are_utf8():
    case = next(c for c in load_cases() if c.id == "a02")
    # Engine may correct only one token inside the labeled phrase.
    start = len(case.text[:case.start].encode())
    fixed = issue(start, start + len("горячий".encode()), "горячую")
    assert assess(case, [fixed]) == "exact"
    assert assess(case, [fixed, issue(0, 4, "Не")]) == "exact_with_other"
    assert assess(case, [issue(start, start + len("горячий".encode()), None)]) == "target_alert_only"
    assert assess(case, [issue(start, start + len("горячий".encode()), "горячего")]) == "wrong_target"
    assert assess(case, [issue(0, 4, "Не")]) == "unrelated_only"
    assert assess(case, []) == "miss"


def test_alternate_answers_have_protected_controls():
    cases = load_cases()
    positive = next(c for c in cases if c.id == "m04")
    start = len(positive.text[:positive.start].encode())
    end = len(positive.text[:positive.end].encode())
    for answer in positive.answers:
        assert assess(positive, [issue(start, end, answer)]) == "exact"
    for numbered, answer in enumerate(positive.corrected, 1):
        clean = next(c for c in cases if c.id == f"gold-m04-{numbered}")
        assert clean.text == answer
        assert assess(clean, []) == "quiet"
        assert assess(clean, [issue(0, 0, "Но ")]) == "clean_edit"
        assert assess(replace(clean, text="Окно"), [issue(0, 2, None)]) == "clean_alert"
