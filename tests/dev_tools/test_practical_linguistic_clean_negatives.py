import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "testdata/fixtures/eval/practical_linguistic_clean_negatives.jsonl"
DATASET = "practical-linguistic-clean-negatives"
BASE_LABELS = {"linguistic", "hard-negative", "clean-reference"}
CATEGORIES = {
    "agreement",
    "government",
    "numerals",
    "coordinated-subjects",
    "preposed-postposed-subjects",
    "relative-clauses",
    "participial-phrases",
    "gerund-constructions",
    "parentheticals",
    "enumerations",
    "subordinate-clauses",
    "ambiguous-morphology",
    "semantic-gender",
    "negation",
    "particles",
    "hyphens",
    "normative-variation",
}


def load_records() -> list[dict]:
    records = []
    for line_number, line in enumerate(FIXTURE.read_text(encoding="utf-8").splitlines(), 1):
        assert line.strip(), f"{FIXTURE}:{line_number}: blank JSONL line"
        payload = json.loads(line)
        assert isinstance(payload, dict), f"{FIXTURE}:{line_number}: expected JSON object"
        records.append(payload)
    return records


def test_practical_linguistic_clean_negatives_are_clean_and_well_formed() -> None:
    records = load_records()
    assert 100 <= len(records) <= 180
    assert len(records) == 136

    ids = []
    texts = []
    for index, record in enumerate(records, 1):
        expected_id = f"{DATASET}/{index:03d}"
        assert record["id"] == expected_id
        ids.append(record["id"])

        text = record["input"]
        assert isinstance(text, str) and text == text.strip() and text
        assert record["correction"] == text
        assert record["targets"] == [text]
        assert record["edits"] == []
        assert record["dataset"] == DATASET
        assert record["source_file"] == "curated-independent"
        texts.append(text)

        labels = record["labels"]
        assert isinstance(labels, list)
        assert len(labels) == len(set(labels))
        assert BASE_LABELS <= set(labels)

        metadata = record["metadata"]
        assert metadata["curated"] is True
        assert metadata["expected_rule_ids"] == []
        assert metadata["selection_basis"] == "linguistic-phenomenon"
        category = metadata["primary_category"]
        assert category in CATEGORIES
        assert category in labels
        assert set(labels) - BASE_LABELS == {category}

    assert len(ids) == len(set(ids))
    assert len(texts) == len(set(texts))


def test_practical_linguistic_clean_negatives_cover_required_categories_evenly() -> None:
    records = load_records()
    counts = Counter(record["metadata"]["primary_category"] for record in records)
    assert set(counts) == CATEGORIES
    assert counts == Counter({category: 8 for category in CATEGORIES})
