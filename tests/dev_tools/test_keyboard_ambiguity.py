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
