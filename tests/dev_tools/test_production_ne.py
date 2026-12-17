import json
from collections import Counter

import pytest

from scripts.eval.production_ne import Case, assess, load_cases, score, variants


def issue(left, right, replacement):
    return {"span": {"start": left, "end": right}, "replacement": replacement}


def test_fixture_has_distinct_words_and_checks_positive_cases_before_their_pairs():
    cases = load_cases()
    assert Counter(c.group for c in cases) == {
        "plain": 16, "combined": 20, "clean": 20, "lexical": 10, "scope": 8, "paired": 36,
    }
    positives = [c for c in cases if c.group in {"plain", "combined"}]
    assert len({c.target for c in positives}) == len(positives)
    assert [c.text for c in cases[-36:]] == [
        c.text.replace(c.target, c.replacement) for c in positives
    ]


def test_exact_requires_the_token_byte_span_and_no_competing_edits_to_pass():
    case = Case("a", "combined", "🌊 ты неплывёш", "неплывёш", "не плывёшь")
    a = len("🌊 ты ".encode())
    b = len(case.text.encode())
    exact = issue(a, b, "не плывёшь")
    assert assess(case, [exact])["passed"]
    # A sentence-level replacement is not a usable word-level suggestion.
    assert not assess(case, [issue(0, b, "🌊 ты не плывёшь")])["exact"]
    assert not assess(case, [issue(a, b, None)])["exact"]
    for unsafe in (issue(a, a + 4, ""), issue(a, b, "плывёшь"), issue(0, b, "🌊 ты плывёшь")):
        result = assess(case, [exact, unsafe])
        assert result["exact"] and result["lost_ne"] and not result["passed"]
    with pytest.raises(ValueError):
        assess(case, [issue(a + 1, b, "не плывёшь")])


def test_lexicalized_verb_can_be_skipped_but_not_split():
    case = Case("a", "lexical", "ты недоплачиваеш", "недоплачиваеш", "недоплачиваешь")
    a, b = len("ты ".encode()), len(case.text.encode())
    assert assess(case, [])["passed"]
    assert assess(case, [issue(a, b, "недоплачиваешь")])["passed"]
    assert not assess(case, [issue(a, b, "не доплачиваешь")])["passed"]


def test_bad_or_missing_results_do_not_count_as_abstentions():
    case = Case("a", "clean", "ты не спишь")
    ok = json.dumps({"version": 1, "id": "a", "issues": []})
    for bad in ("", ok + "\n" + ok, json.dumps({"id": "a", "version": 1, "error": "oops"})):
        with pytest.raises(ValueError):
            score([case], bad)


def test_stress_variants_keep_the_same_verbs_separate_from_primary_counts():
    primary = load_cases()
    stress = variants(primary)
    assert len(primary) == 110
    assert len({c.id for c in primary + stress}) == 490
    assert Counter(c.group for c in stress) == {"combined": 100, "scope": 260, "paired": 20}
    upper = next(c for c in stress if c.id.startswith("upper-"))
    assert upper.text.isupper() and upper.replacement.startswith("НЕ ")
    a, b = len("ТЫ ".encode()), len(upper.text.encode())
    assert assess(upper, [issue(a, b, upper.replacement)])["passed"]
    assert assess(upper, [issue(a, b, upper.replacement[3:])])["lost_ne"]
