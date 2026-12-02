from pathlib import Path

from scripts.morph.validate_demo_adjective_paradigms import expected_rows, validate

DEMO = Path("data/lexicon/demo_morph.tsv")
INVENTORY = Path("testdata/fixtures/morph/demo_adjective_paradigms.tsv")


def test_reviewed_paradigms_match_demo():
    lemmas, readings = expected_rows(INVENTORY)
    assert len(lemmas) == 40
    assert len(readings) == 1080
    assert validate(DEMO, INVENTORY) == []


def test_missing_duplicate_and_invalid_readings_are_detected(tmp_path):
    demo = tmp_path / "demo.tsv"
    lines = DEMO.read_text(encoding="utf-8").splitlines()
    valid = next(line for line in lines if line.startswith("красивому\tкрасивый\tADJ\t"))
    damaged = valid.replace("красивому", "красивыйому", 1)
    demo.write_text("\n".join([line for line in lines if line != valid] + [damaged, damaged]), encoding="utf-8")
    errors = validate(demo, INVENTORY)
    assert any("missing reviewed reading" in e and "красивому" in e for e in errors)
    assert any("unexpected reviewed reading" in e and "красивыйому" in e and "count 2" in e for e in errors)


def test_missing_or_malformed_inventory_fails_closed(tmp_path):
    path = tmp_path / "inventory.tsv"
    assert validate(DEMO, path)
    path.write_text("неполная\tстрока\n", encoding="utf-8")
    assert any("expected 14" in e for e in validate(DEMO, path))
