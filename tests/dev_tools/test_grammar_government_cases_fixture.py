from __future__ import annotations

import json
from collections import Counter
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "testdata/fixtures/eval/grammar_government_cases.jsonl"
DATASET = "grammar-government-cases"
SOURCE_FILE = "testdata/fixtures/eval/grammar_government_cases.jsonl"
COMMON_LABELS = {"grammar", "government", "technical"}
SUBTASKS = {
    "subtask:verb-government",
    "subtask:adjective-government",
    "subtask:prepositional-valency",
    "subtask:case-role",
    "subtask:noun-government",
    "subtask:numeral-government",
    "subtask:compound-numerals",
    "subtask:quantitative-constructions",
    "subtask:preposition-case",
}
ENGINE_COUPLING_KEYS = {
    "expected_rule_ids",
    "orthos_rule_mapping",
    "expected_issues",
    "input_must_trigger",
    "correction_silent_rules",
}


def _records() -> list[dict[str, object]]:
    records: list[dict[str, object]] = []
    for line_number, line in enumerate(FIXTURE.read_text(encoding="utf-8").splitlines(), start=1):
        assert line == line.strip(), f"line {line_number}: leading/trailing whitespace"
        record = json.loads(line)
        assert isinstance(record, dict), f"line {line_number}: expected JSON object"
        records.append(record)
    return records


def test_grammar_government_cases_fixture_structure() -> None:
    records = _records()
    assert 90 <= len(records) <= 160

    ids: set[str] = set()
    inputs: set[str] = set()
    corrections: set[str] = set()
    subtasks: Counter[str] = Counter()

    required_keys = {
        "id",
        "dataset",
        "source_file",
        "input",
        "correction",
        "targets",
        "edits",
        "labels",
        "metadata",
    }

    for index, record in enumerate(records, start=1):
        assert set(record) == required_keys, f"record {index}: unexpected schema keys"
        record_id = record["id"]
        dirty = record["input"]
        correct = record["correction"]
        labels = record["labels"]
        metadata = record["metadata"]

        assert record_id == f"grammar-government/{index:03d}"
        assert record_id not in ids
        ids.add(record_id)

        assert record["dataset"] == DATASET
        assert record["source_file"] == SOURCE_FILE
        assert isinstance(dirty, str) and dirty.strip() == dirty and dirty
        assert isinstance(correct, str) and correct.strip() == correct and correct
        assert dirty != correct, f"{record_id}: pair must be dirty/correct"
        assert dirty not in inputs, f"{record_id}: duplicate dirty text"
        assert correct not in corrections, f"{record_id}: duplicate correction"
        inputs.add(dirty)
        corrections.add(correct)

        assert record["targets"] == [correct]
        assert record["edits"] == []
        assert isinstance(labels, list) and len(labels) == len(set(labels))
        assert COMMON_LABELS.issubset(labels)
        record_subtasks = [label for label in labels if isinstance(label, str) and label.startswith("subtask:")]
        assert len(record_subtasks) == 1, f"{record_id}: expected exactly one subtask label"
        assert record_subtasks[0] in SUBTASKS
        subtasks[record_subtasks[0]] += 1

        assert metadata == {"curated": True, "paired_differential": True}
        assert "expectations" not in record
        assert not (ENGINE_COUPLING_KEYS & set(metadata)), f"{record_id}: gold must stay engine-agnostic"

    assert set(subtasks) == SUBTASKS
    assert min(subtasks.values()) >= 10
