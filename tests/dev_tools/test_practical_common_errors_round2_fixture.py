import json
from collections import Counter
from pathlib import Path

from scripts.eval.suite_orchestration import audit_suite, load_manifest

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "testdata/fixtures/eval/practical_common_errors_round2.jsonl"
DATASET = "practical-common-errors-round2"
EXPECTED_CLASSES = {
    "vowel-spelling",
    "paired-consonants",
    "double-consonants",
    "hard-soft-signs",
    "hyphenation",
    "verb-tsya",
    "verb-endings",
    "noun-case-forms",
    "agreement",
    "government",
    "pronoun-forms",
    "preposition-usage",
}


def load_records() -> list[dict]:
    records: list[dict] = []
    for line_number, line in enumerate(FIXTURE.read_text(encoding="utf-8").splitlines(), 1):
        assert line.strip(), f"{FIXTURE}:{line_number}: blank JSONL line"
        payload = json.loads(line)
        assert isinstance(payload, dict), f"{FIXTURE}:{line_number}: record must be an object"
        records.append(payload)
    return records


def test_round2_fixture_balanced_blind_positive_pairs() -> None:
    records = load_records()
    assert len(records) >= 120
    assert len({record["id"] for record in records}) == len(records)
    assert len({record["input"] for record in records}) == len(records)
    assert len({record["correction"] for record in records}) == len(records)

    classes = Counter()
    for record in records:
        assert record["id"].startswith("practical-common-errors-round2/")
        assert record["dataset"] == DATASET
        assert record["source_file"] == "testdata/fixtures/eval/practical_common_errors_round2.jsonl"
        dirty = record["input"]
        correction = record["correction"]
        assert isinstance(dirty, str) and dirty.strip()
        assert isinstance(correction, str) and correction.strip()
        assert dirty != correction
        assert record["targets"] == [correction]
        assert record["edits"] == []
        assert "practical" in record["labels"]
        assert "dirty" in record["labels"]
        metadata = record["metadata"]
        assert metadata["curated"] is True
        assert metadata["task"] == DATASET
        assert metadata["blind_positive"] is True
        assert metadata["expected_dirty"] is True
        error_class = metadata["error_class"]
        assert error_class in EXPECTED_CLASSES
        assert error_class in record["labels"]
        classes[error_class] += 1

    assert set(classes) == EXPECTED_CLASSES
    assert min(classes.values()) >= 8
    assert max(classes.values()) - min(classes.values()) <= 2


def test_round2_fixture_passes_practical_structural_audit(tmp_path: Path) -> None:
    manifest = tmp_path / "round2.manifest.json"
    manifest.write_text(
        json.dumps(
            {
                "schema_version": 1,
                "name": "practical-common-errors-round2-structural",
                "structural_gates": {
                    "min_total_records": 120,
                    "min_dirty_records": 120,
                    "min_category_records": {"practical-common-errors-round2": 120},
                    "min_dataset_records": {DATASET: 120},
                    "min_domain_records": {"orthography": 70, "morphology": 40, "grammar": 20},
                    "max_malformed_records": 0,
                    "max_duplicate_id_groups": 0,
                    "max_duplicate_text_groups": 0,
                    "max_dirty_without_correction": 0,
                    "max_contradictory_clean_expectation": 0,
                    "max_missing_labels": 0,
                },
                "slices": [
                    {
                        "name": DATASET,
                        "path": "testdata/fixtures/eval/practical_common_errors_round2.jsonl",
                        "categories": ["practical-common-errors-round2"],
                        "min_records": 120,
                        "quality": {"enabled": False},
                    }
                ],
            },
            ensure_ascii=False,
        ),
        encoding="utf-8",
    )
    report = audit_suite(load_manifest(manifest, ROOT))
    assert report["totals"]["total_records"] == 120
    assert report["totals"]["dirty_records"] == 120
    assert report["totals"]["clean_records"] == 0
    assert all(not findings for findings in report["findings"].values())
    assert report["structural_gate"]["passed"] is True
