import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "testdata/fixtures/eval/practical_common_errors_round2_clean.jsonl"
DATASET = "practical-common-errors-round2-clean"
BASE_LABELS = {"practical-common-errors-round2", "hard-negative", "clean-reference"}
CATEGORIES = {
    "real-word-minimal-pairs",
    "prefix-semantic-pairs",
    "normative-suspicious-vowels",
    "paired-consonant-real-words",
    "double-consonant-near-misses",
    "sign-boundary-morphology",
    "verb-suffix-near-misses",
    "verb-ending-irregulars",
    "noun-case-near-misses",
    "pronoun-near-misses",
    "function-word-vs-noun-readings",
    "particles-adverbs-hyphens",
    "paronym-contexts",
    "government-collocation-controls",
    "quoted-colloquial-material",
    "technical-identifier-mentions",
    "homonym-contexts",
    "normative-morphology-variants",
}


def load_records() -> list[dict]:
    records = []
    for line_number, line in enumerate(FIXTURE.read_text(encoding="utf-8").splitlines(), 1):
        assert line.strip(), f"{FIXTURE}:{line_number}: blank JSONL line"
        payload = json.loads(line)
        assert isinstance(payload, dict), f"{FIXTURE}:{line_number}: expected JSON object"
        records.append(payload)
    return records


def test_practical_common_errors_round2_clean_fixture_is_well_formed() -> None:
    records = load_records()
    assert len(records) == 144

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
        assert metadata["selection_basis"] == "common-error-hard-negative"
        category = metadata["primary_category"]
        assert category in CATEGORIES
        assert category in labels
        assert set(labels) - BASE_LABELS == {category}

    assert len(ids) == len(set(ids))
    assert len(texts) == len(set(texts))


def test_practical_common_errors_round2_clean_fixture_has_broad_adversarial_coverage() -> None:
    records = load_records()
    counts = Counter(record["metadata"]["primary_category"] for record in records)
    assert len(CATEGORIES) >= 12
    assert set(counts) == CATEGORIES
    assert counts == Counter({category: 8 for category in CATEGORIES})

    by_category = {
        category: [record["input"] for record in records if record["metadata"]["primary_category"] == category]
        for category in CATEGORIES
    }
    assert all("«" in text and "»" in text for text in by_category["quoted-colloquial-material"])
    assert all("`" in text for text in by_category["technical-identifier-mentions"])
    function_word_text = " ".join(by_category["function-word-vs-noun-readings"]).lower()
    for marker in ("в течении", "в течение", "в следствии", "вследствие", "на счёт", "насчёт", "на встречу", "навстречу"):
        assert marker in function_word_text
