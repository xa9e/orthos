import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "testdata/fixtures/eval/technical_orthography_cases.jsonl"
CATEGORIES = {
    "technical-name-casing",
    "mixed-alphabet",
    "technical-compound-hyphen",
    "particle-hyphen",
    "joined-separated",
}


def load_records() -> list[dict]:
    return [
        json.loads(line)
        for line in FIXTURE.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def test_technical_orthography_fixture_is_positive_labeled_and_bounded() -> None:
    records = load_records()
    assert 80 <= len(records) <= 150
    ids = [record["id"] for record in records]
    assert len(ids) == len(set(ids))

    category_counts: Counter[str] = Counter()
    for record in records:
        assert record["dataset"] == "technical-orthography-cases"
        assert record["source_file"] == "curated-eval25-a06"
        assert record["input"] != record["correction"], record["id"]
        assert record["correction"] in record["targets"]
        assert record["edits"] == []

        labels = record["labels"]
        assert {"technical", "technical-orthography", "positive"} <= set(labels)
        primary = CATEGORIES & set(labels)
        assert len(primary) == 1, (record["id"], primary)
        category_counts.update(primary)

        metadata = record["metadata"]
        assert metadata["curated"] is True
        expected = metadata["expected_rule_ids"]
        assert isinstance(expected, list) and len(expected) == 1
        assert expected[0].startswith("ru.orthography.")

    assert set(category_counts) == CATEGORIES
    assert all(count >= 10 for count in category_counts.values())

    all_labels = {label for record in records for label in record["labels"]}
    required_subtopics = {
        "brand",
        "library",
        "protocol",
        "product",
        "cli",
        "hyphenation",
        "particle",
        "spacing",
        "mixed-latin-cyrillic",
    }
    assert required_subtopics <= all_labels
