import json
import re
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "testdata/fixtures/eval/orthography_spelling_cases.jsonl"
RULES = ROOT / "rules"

EXPECTED_CATEGORY_COUNTS = {
    "dictionary-spelling": 36,
    "mixed-alphabet": 10,
    "ne-spelling": 14,
    "hyphen-spacing": 26,
    "temporal-preposition": 7,
    "tsya": 8,
    "zhi-shi-cha-shcha": 6,
    "prefix-spelling": 8,
    "suffix-compound": 5,
}


def load_records() -> list[dict]:
    records = []
    for line_number, line in enumerate(FIXTURE.read_text(encoding="utf-8").splitlines(), 1):
        assert line.strip(), f"{FIXTURE}:{line_number}: blank JSONL line"
        payload = json.loads(line)
        assert isinstance(payload, dict), f"{FIXTURE}:{line_number}: record must be an object"
        records.append(payload)
    return records


def implemented_rule_ids() -> set[str]:
    implemented: set[str] = set()
    for path in RULES.rglob("*.yaml"):
        text = path.read_text(encoding="utf-8")
        blocks = re.split(r"(?m)(?=^- id: )", text)
        for block in blocks:
            match = re.match(r"- id: (ru\.orthography\.[^\n]+)", block)
            if not match:
                continue
            status = re.search(r"(?m)^  status: ([^\n]+)", block)
            if status and status.group(1).strip() == "implemented":
                implemented.add(match.group(1).strip())
    return implemented


def test_spelling_fixture_schema_and_pair_integrity() -> None:
    records = load_records()
    assert 80 <= len(records) <= 150
    ids = [record.get("id") for record in records]
    assert all(isinstance(record_id, str) and record_id.startswith("orthography-spelling/") for record_id in ids)
    assert len(ids) == len(set(ids))

    pairs: set[tuple[str, str]] = set()
    for record in records:
        assert record.get("dataset") == "orthography-spelling-cases"
        assert record.get("source_file") == "testdata/fixtures/eval/orthography_spelling_cases.jsonl"
        dirty = record.get("input")
        correct = record.get("correction")
        assert isinstance(dirty, str) and dirty.strip()
        assert isinstance(correct, str) and correct.strip()
        assert dirty != correct, f"{record['id']}: every row must be a dirty/correct pair"
        assert record.get("targets") == [correct]
        assert record.get("edits") == []
        pair = (dirty, correct)
        assert pair not in pairs, f"{record['id']}: duplicate dirty/correct pair"
        pairs.add(pair)


def test_spelling_fixture_has_task_and_context_coverage() -> None:
    records = load_records()
    categories = Counter()
    technical = 0
    near_miss = 0
    for record in records:
        labels = record.get("labels")
        assert isinstance(labels, list) and len(labels) >= 3
        assert labels[0:2] == ["orthography", "spelling"]
        category = labels[2]
        assert isinstance(category, str) and category
        categories[category] += 1
        technical += "technical" in labels
        near_miss += "near-miss" in labels
        metadata = record.get("metadata")
        assert isinstance(metadata, dict)
        assert metadata.get("curated") is True
        assert metadata.get("task") == "orthography-spelling"

    assert categories == Counter(EXPECTED_CATEGORY_COUNTS)
    assert technical >= 50, "fixture must substantially exercise realistic technical prose"
    assert near_miss >= 50, "fixture must substantially exercise near-miss spelling errors"


def test_expected_rule_ids_only_claim_implemented_orthography_contracts() -> None:
    records = load_records()
    implemented = implemented_rule_ids()
    claimed = 0
    unclaimed = 0
    for record in records:
        metadata = record["metadata"]
        if "expected_rule_ids" not in metadata:
            unclaimed += 1
            continue
        expected = metadata["expected_rule_ids"]
        assert isinstance(expected, list) and expected, f"{record['id']}: dirty rows must not use an empty exact contract"
        assert len(expected) == len(set(expected))
        for rule_id in expected:
            assert rule_id.startswith("ru.orthography."), f"{record['id']}: expected rule must be orthography"
            assert rule_id in implemented, f"{record['id']}: expected rule is not implemented: {rule_id}"
        claimed += 1

    assert claimed >= 50, "enough rows should exercise explicit implemented rule contracts"
    assert unclaimed >= 30, "planned/research and uncovered spelling cases must remain honest recall probes"
