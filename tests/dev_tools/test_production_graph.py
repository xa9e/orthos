from collections import Counter

from scripts.eval.production_graph import load_cases, outcome
from scripts.eval.production_ne import Case


def test_raw_pairs_and_cache_stress_are_separate_groups():
    cases = load_cases()
    assert Counter(c.group for c in cases) == {
        "number": 30, "person": 6, "choices": 4, "corrected": 36,
        "scope": 30, "literal": 16, "known": 16, "collision": 16, "bare": 18,
        "repeated": 36, "mixed": 36,
    }
    assert all(c.text.count(c.target) == 2 for c in cases if c.group in {"mixed", "repeated"})
    assert sum("\r\n" in c.text for c in cases) == 1


def review(target, options, left, subject=None):
    span = {"start": left, "end": left + len(target.encode())}
    kind = "keyboard_neighbor_choices"
    facts = [{"key": "edit_policy", "value": "review_only"}]
    issue = {"severity": "info", "span": span}
    if subject:
        kind = "keyboard_neighbor_subject_agreement"
        issue["replacement"] = options[0]
        facts.append({"key": "keyboard_controller", "value": subject,
                      "span": {"start": left - 1 - len(subject.encode()), "end": left - 1}})
    proof = {"facts": facts, "kind": "lexical_conflict"}
    proof["conflict"] = {"span": span, "kind": kind, "observed": [target], "expected": options}
    return dict(issue, proof=proof)


def test_every_occurrence_needs_its_own_answer_controller_and_review_policy():
    target = "пишкт"
    c = Case("x", "repeated", "🙂 он пишкт. они пишкт", target, "пишет|пишут")
    left = len("🙂 он ".encode())
    right = len("🙂 он пишкт. они ".encode())
    first = review(target, ["пишет"], left, "он")
    second = review(target, ["пишут"], right, "они")
    assert outcome(c, [first, second]) == "exact"
    assert outcome(c, [first]) == "wrong_count"
    assert outcome(c, [first, first]) == "wrong_span"
    assert outcome(c, [first, review(target, ["пишет"], right, "они")]) == "wrong_review"
    assert outcome(c, [first, review(target, ["пишут"], right, "он")]) == "wrong_review"
    first["proof"]["facts"].pop(0)
    assert outcome(c, [first, second]) == "wrong_review"
    mixed = Case("y", "mixed", "🙂 ты пишкт. они пишкт", target, "-|пишут")
    assert outcome(mixed, [second]) == "exact"
    assert outcome(mixed, [first]) == "wrong_span"
    assert outcome(mixed, [first, second]) == "wrong_count"


def test_ambiguity_must_not_be_promoted_or_silently_dropped():
    c = Case("a", "choices", "наьираемого сыра", "наьираемого", "набираемого|натираемого")
    pair = review(c.target, ["натираемого", "набираемого"], 0)
    assert outcome(c, [pair]) == "both"
    assert outcome(c, [dict(pair, replacement="натираемого")]) == "wrong_review"
    assert outcome(c, []) == "miss"
    assert outcome(Case("ok", "literal", c.text), [pair]) == "unexpected"
    pair["proof"]["conflict"]["expected"] = ["натираемого"] * 2
    assert outcome(c, [pair]) == "wrong_review"


def test_inventory_discovers_pairs_not_fixed_typos_and_vetoes_partial_paradigms():
    from scripts.eval.graph_inventory import domains, same_verb

    words = {"бродит", "бродим", "пишет", "пишем", "пишут", "смотрим", "смотрит"}
    expected = {("бродии", "бродит", "бродим", "мы"),
                ("пишкт", "пишет", "пишут", "они"), ("пишеи", "пишет", "пишем", "мы")}
    assert set(domains(words)) == expected
    assert set(domains(words | {"пишкт"})) == {pair for pair in expected if pair[0] != "пишкт"}

    def verb(number, person, lemma=1):
        return {"pos": "Verb", "lemma_id": lemma,
                "features": {"mood": "Indicative", "tense": "Present",
                             "person": person, "number": number}}

    forms = {"пишет": [verb("Singular", "Third")], "пишем": [verb("Plural", "First")]}
    assert same_verb(forms, "пишет", "пишем", "мы")
    assert not same_verb(forms, "пишет", "пишем", "они")
    forms["пишем"].append(verb("Plural", "First", lemma=2))
    assert not same_verb(forms, "пишет", "пишем", "мы")
    forms["пишем"] = []
    assert not same_verb(forms, "пишет", "пишем", "мы")


def test_inventory_separates_legacy_duplicate_and_compares_bulk_by_case():
    import json

    from scripts.eval.graph_inventory import compact, summarize

    cases = [Case("a", "other_edit", "он бродии", "бродии", "бродит"),
             Case("b", "other_edit", "мы бродии", "бродии", "бродим")]
    legacy = {"span": {"start": 5, "end": 17}, "replacement": "броди", "rule_id": "spelling",
              "proof": {"conflict": {"kind": "duplicated_letter_in_unknown_word"}}}
    lines = [dict(id=case.id, version=1, issues=[legacy]) for case in cases]
    output = "\n".join(map(json.dumps, lines))
    report = {}
    for key, bulk in (("baseline", "a"), ("candidate", "b")):
        result = summarize(cases, output)
        assert result["queries"]["other_edit"]["collapsed_duplicate"] == 2
        result["auto"] = {"applied": {bulk: "sha256"}}
        report[key] = {"chat": result}
    compact(cases, report)
    assert report["changed_bulk_results"] == 2
    assert report["changed_predictions"] == {}
    assert "броди" not in json.dumps(report, ensure_ascii=False)
