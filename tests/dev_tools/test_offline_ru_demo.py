from scripts.eval.offline_ru_demo import char_offset, summarize


def test_whole_context_proposal_counts_if_it_fixes_the_target_only():
    sample = {"text": "девочка пришёл домой", "target": "пришёл", "expected": "пришла"}
    assert summarize(sample, [(0, 14, "agreement", ["Девочка пришла"])]) == "exact"
    assert summarize(sample, [(0, 14, "agreement", ["Ребёнок пришёл"])]) == "flagged_only"
    assert summarize(sample, [(0, 7, "UPPERCASE_SENTENCE_START", ["Девочка"])]) == "missed"


def test_typography_is_not_evidence_of_a_spelling_hit():
    sample = {"text": "врятли", "target": "врятли", "expected": "вряд ли"}
    assert summarize(sample, [(0, 6, "UPPERCASE_SENTENCE_START", ["Врятли"])]) == "missed"
    assert summarize(sample, [(0, 6, "dictionary", ["вря тли", "вряд ли"])]) == "exact"


def test_offset_conversion_does_not_equate_byte_and_utf16_offsets():
    text = "🙂 ё"
    assert char_offset(text, 5, "utf-8") == 2
    assert char_offset(text, 6, "utf-16-le") == 2
