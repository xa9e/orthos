import pytest

from scripts.eval.keyboard_ambiguity import KEYS, channel, inject, inventory


def test_geometry_and_reversible_edits():
    assert len(KEYS) == 32
    for a in KEYS:
        for b in KEYS:
            assert channel(a, b) == channel(b, a)
    assert channel("ь", "т") == channel("ь", "б") == "direct"
    assert channel("и", "р") == "diagonal"
    for word in ("набирать", "проверка", "программа", "слово"):
        for _, noisy in inject(word):
            active = inventory(noisy, {word}.__contains__)
            assert set().union(*active.values()) == {word}


def test_competing_surfaces_are_not_ordered_preferences():
    forms = {"предлагать", "предавать", "прелагать"}
    assert inventory("предагать", forms.__contains__) == {
        "direct": ["прелагать"], "missing": ["предлагать"], "other": ["предавать"],
    }
    assert inventory("нкжно", {"нежно", "нужно"}.__contains__) == {
        "direct": ["нежно", "нужно"],
    }
    assert inventory("столл", {"стол"}.__contains__) == {"extra": ["стол"]}
    with pytest.raises(ValueError):
        inventory("foo", lambda _: True)


def test_relation_does_not_merge_features_from_incompatible_readings():
    from scripts.eval.keyboard_constraints import support

    def reading(pos, case, number):
        return {"pos": pos, "features": {"case": case, "number": number}}

    forms = {
        "head": [reading("Noun", "Genitive", "Plural")],
        "wrong": [reading("Adjective", "Genitive", "Singular"),
                  reading("Adjective", "Nominative", "Plural")],
        "unknown": [reading("Adjective", None, "Plural")],
        "match": [reading("Adjective", "Genitive", "Plural")],
    }
    assert support(forms, "head", ["wrong", "unknown", "match"], "Noun", "Adjective",
                   ("case", "number")) == ["match"]
