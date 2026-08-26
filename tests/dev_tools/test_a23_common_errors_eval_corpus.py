import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORPUS = ROOT / "testdata/rounds/common-errors24/A23-common-errors-eval.jsonl"
DATASET = "common-errors24-a23-independent-eval"
SOURCE_FILE = "testdata/rounds/common-errors24/A23-common-errors-eval.jsonl"
EXPECTED_CLASSES = {
    "unstressed_vowels",
    "voiced_devoiced_consonants",
    "silent_clusters",
    "doubles",
    "hard_soft_sign",
    "prefix_spellings",
    "suffix_spellings",
    "tsya_tsya",
    "n_nn",
    "ne_ni",
    "solid_separate",
    "hyphens",
    "lexical_misspellings",
}


def load_records() -> list[dict]:
    records = []
    for line_number, line in enumerate(CORPUS.read_text(encoding="utf-8").splitlines(), 1):
        assert line.strip(), f"{CORPUS}:{line_number}: blank JSONL line"
        payload = json.loads(line)
        assert isinstance(payload, dict), f"{CORPUS}:{line_number}: record must be an object"
        records.append(payload)
    return records


def test_a23_eval_schema_ids_and_targets_are_consistent() -> None:
    records = load_records()
    assert len(records) == 164
    ids = [record.get("id") for record in records]
    assert all(isinstance(record_id, str) and record_id.startswith("a23-common-errors/") for record_id in ids)
    assert len(ids) == len(set(ids))

    seen_inputs: set[str] = set()
    for record in records:
        assert record.get("dataset") == DATASET
        assert record.get("source_file") == SOURCE_FILE
        source = record.get("input")
        correction = record.get("correction")
        assert isinstance(source, str) and source.strip()
        assert isinstance(correction, str) and correction.strip()
        assert source not in seen_inputs, f"duplicate source text in {record['id']}"
        seen_inputs.add(source)
        assert record.get("targets") == [correction]
        assert record.get("edits") == []
        labels = record.get("labels")
        assert isinstance(labels, list) and labels[:3] == ["orthography", "spelling", "common-errors24"]
        metadata = record.get("metadata")
        assert isinstance(metadata, dict) and metadata.get("curated") is True
        assert metadata.get("task") == "common-spelling-errors-evaluation"
        assert "expected_rule_ids" not in metadata
        is_clean = source == correction
        assert metadata.get("clean") is is_clean
        assert ("clean" in labels) is is_clean
        assert ("dirty" in labels) is (not is_clean)


def test_a23_eval_is_balanced_and_has_substantial_hard_negatives() -> None:
    records = load_records()
    dirty = [record for record in records if record["input"] != record["correction"]]
    clean = [record for record in records if record["input"] == record["correction"]]
    assert len(dirty) == 104
    assert len(clean) == 60

    dirty_by_class = Counter(record["metadata"]["error_class"] for record in dirty)
    clean_by_class = Counter(record["metadata"]["error_class"] for record in clean)
    assert set(dirty_by_class) == EXPECTED_CLASSES
    assert set(clean_by_class) == EXPECTED_CLASSES
    assert set(dirty_by_class.values()) == {8}
    assert min(clean_by_class.values()) >= 4
    assert max(clean_by_class.values()) <= 5

    hard_negative_groups = Counter(record["metadata"].get("hard_negative_group") for record in clean)
    assert hard_negative_groups == Counter({"linguistic": 36, "technical_code_proper": 24})
    assert all(len(record["input"].split()) >= 7 for record in clean)
    technical = [record for record in clean if record["metadata"].get("hard_negative_group") == "technical_code_proper"]
    assert all("technical-or-proper-name" in record["labels"] for record in technical)


def test_a23_eval_does_not_copy_existing_eval_fixture_sentences() -> None:
    records = load_records()
    legacy_inputs: set[str] = set()
    legacy_pairs: set[tuple[str, str]] = set()
    for fixture in (ROOT / "testdata/fixtures/eval").glob("*.jsonl"):
        for line in fixture.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            payload = json.loads(line)
            source = str(payload.get("input", ""))
            correction = str(payload.get("correction", ""))
            legacy_inputs.add(source)
            legacy_pairs.add((source, correction))

    assert not {record["input"] for record in records} & legacy_inputs
    assert not {(record["input"], record["correction"]) for record in records} & legacy_pairs
