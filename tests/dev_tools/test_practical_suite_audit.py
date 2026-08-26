import json
from pathlib import Path

import pytest

from scripts.eval.suite_orchestration import ManifestError, audit_suite, load_manifest
from scripts.eval.suite_orchestration.runner import benchmark_command

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_MANIFEST = ROOT / "testdata/fixtures/eval/practical-suite.manifest.json"


def record(
    record_id: str,
    text: str,
    *,
    correction: str | None = None,
    dataset: str = "unit",
    labels: list[str] | None = None,
    metadata: dict | None = None,
    expectations: dict | None = None,
) -> dict:
    correction = text if correction is None else correction
    payload = {
        "id": record_id,
        "dataset": dataset,
        "source_file": "unit.jsonl",
        "input": text,
        "correction": correction,
        "targets": [correction] if correction else [],
        "edits": [],
        "labels": ["unit"] if labels is None else labels,
        "metadata": {} if metadata is None else metadata,
    }
    if expectations is not None:
        payload["expectations"] = expectations
    return payload


def write_jsonl(path: Path, rows: list[dict | str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as out:
        for row in rows:
            if isinstance(row, str):
                out.write(row + "\n")
            else:
                out.write(json.dumps(row, ensure_ascii=False, sort_keys=True) + "\n")


def write_manifest(root: Path, slices: list[dict], gates: dict | None = None) -> Path:
    path = root / "suite.json"
    path.write_text(
        json.dumps(
            {
                "schema_version": 1,
                "name": "unit-suite",
                "structural_gates": gates or {},
                "slices": slices,
            },
            ensure_ascii=False,
            sort_keys=True,
        ),
        encoding="utf-8",
    )
    return path


def test_default_practical_suite_structural_gate_passes() -> None:
    manifest = load_manifest(DEFAULT_MANIFEST, ROOT)
    report = audit_suite(manifest)

    assert report["totals"]["total_records"] >= 380
    assert report["totals"]["valid_records"] >= 380
    assert report["totals"]["malformed_records"] == 0
    assert report["totals"]["clean_records"] >= 153
    assert report["totals"]["dirty_records"] >= 227
    assert report["counts"]["categories"]["gec-regression"] >= 61
    assert report["counts"]["categories"]["practical"] >= 380
    assert report["counts"]["categories"]["technical"] >= 319
    assert report["counts"]["datasets"]["technical-practical"] >= 319
    assert report["counts"]["domains"]["grammar"] >= 153
    assert report["counts"]["domains"]["orthography"] >= 49
    assert report["counts"]["domains"]["punctuation"] >= 39
    assert all(not values for values in report["findings"].values())
    assert report["structural_gate"]["passed"] is True


def test_audit_reports_structural_problems_without_running_checker(tmp_path: Path) -> None:
    first = tmp_path / "first.jsonl"
    second = tmp_path / "second.jsonl"
    shared_text = "Одинаковый текст."
    write_jsonl(
        first,
        [
            record("dup", shared_text, labels=["grammar"]),
            record(
                "dirty-no-correction",
                "Он ошибается.",
                correction="",
                labels=["grammar"],
                expectations={"input_must_trigger": ["ru.grammar.demo"]},
            ),
            record(
                "contradictory",
                "Ошибочная форма.",
                correction="Исправленная форма.",
                labels=["clean-reference", "orthography"],
                metadata={"expected_rule_ids": []},
            ),
            record("missing-labels", "Без метки.", labels=[]),
            "{not-json",
            {"id": "schema-broken", "labels": ["grammar"]},
        ],
    )
    write_jsonl(
        second,
        [
            record("dup", "Другой текст.", labels=["punctuation"]),
            record("other", shared_text, labels=["spelling"]),
        ],
    )
    manifest_path = write_manifest(
        tmp_path,
        [
            {"name": "z-second", "path": "second.jsonl", "categories": ["beta"], "min_records": 2},
            {"name": "a-first", "path": "first.jsonl", "categories": ["alpha"], "min_records": 4},
        ],
        {
            "min_total_records": 6,
            "min_category_records": {"alpha": 4, "beta": 2},
            "min_domain_records": {"grammar": 2, "orthography": 1, "punctuation": 1},
            "max_malformed_records": 0,
            "max_duplicate_id_groups": 0,
            "max_duplicate_text_groups": 0,
            "max_dirty_without_correction": 0,
            "max_contradictory_clean_expectation": 0,
            "max_missing_labels": 0,
        },
    )

    manifest = load_manifest(manifest_path, tmp_path)
    first_report = audit_suite(manifest)
    second_report = audit_suite(manifest)

    assert first_report == second_report
    assert [item["name"] for item in first_report["slices"]] == ["a-first", "z-second"]
    assert first_report["totals"] == {
        "total_records": 8,
        "valid_records": 6,
        "malformed_records": 2,
        "clean_records": 4,
        "dirty_records": 2,
    }
    assert len(first_report["findings"]["duplicate_ids"]) == 1
    assert len(first_report["findings"]["duplicate_texts"]) == 1
    assert len(first_report["findings"]["dirty_without_correction"]) == 1
    assert len(first_report["findings"]["contradictory_clean_expectation"]) == 1
    assert len(first_report["findings"]["missing_labels"]) == 1
    assert first_report["counts"]["domains"] == {
        "grammar": 2,
        "orthography": 2,
        "punctuation": 1,
    }
    assert first_report["structural_gate"]["passed"] is False
    failure_metrics = set(first_report["structural_gate"]["failure_metrics"])
    assert {
        "malformed_records",
        "duplicate_id_groups",
        "duplicate_text_groups",
        "dirty_without_correction",
        "contradictory_clean_expectation",
        "missing_labels",
    } <= failure_metrics


def test_quality_gate_is_explicit_opt_in(tmp_path: Path) -> None:
    fixture = tmp_path / "slice.jsonl"
    write_jsonl(fixture, [record("r1", "Текст.")])
    gate = tmp_path / "gate.json"
    gate.write_text("{}", encoding="utf-8")
    manifest_path = write_manifest(
        tmp_path,
        [
            {
                "name": "slice",
                "path": "slice.jsonl",
                "categories": ["practical"],
                "quality": {"gate_config": "gate.json"},
            }
        ],
    )
    manifest = load_manifest(manifest_path, tmp_path)
    slice_config = manifest.slices[0]

    observational = benchmark_command(
        manifest,
        slice_config,
        tmp_path / "report.json",
        checker_bin=tmp_path / "orthos",
        rules=tmp_path / "rules",
        morph_lexicon=None,
        quality_gates=False,
    )
    gated = benchmark_command(
        manifest,
        slice_config,
        tmp_path / "report.json",
        checker_bin=tmp_path / "orthos",
        rules=tmp_path / "rules",
        morph_lexicon=None,
        quality_gates=True,
    )

    assert "--gate-config" not in observational
    assert "--gate-config" in gated
    assert observational[:2] == gated[:2]


def test_manifest_rejects_duplicate_slice_paths(tmp_path: Path) -> None:
    fixture = tmp_path / "slice.jsonl"
    write_jsonl(fixture, [record("r1", "Текст.")])
    manifest_path = write_manifest(
        tmp_path,
        [
            {"name": "one", "path": "slice.jsonl", "categories": ["a"]},
            {"name": "two", "path": "slice.jsonl", "categories": ["b"]},
        ],
    )
    with pytest.raises(ManifestError, match="duplicate slice path"):
        load_manifest(manifest_path, tmp_path)
