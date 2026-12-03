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

    assert report["totals"]["total_records"] >= 2224
    assert report["totals"]["valid_records"] >= 2224
    assert report["totals"]["malformed_records"] == 0
    assert report["totals"]["clean_records"] >= 1028
    assert report["totals"]["dirty_records"] >= 1196
    assert report["counts"]["categories"]["gec-regression"] >= 61
    assert report["counts"]["categories"]["practical"] >= 2224
    assert report["counts"]["categories"]["technical"] >= 319
    assert report["counts"]["datasets"]["technical-practical"] >= 319
    assert report["counts"]["datasets"]["practical-common-errors-round2"] >= 120
    assert report["counts"]["datasets"]["practical-common-errors-round2-clean"] >= 144
    assert report["counts"]["datasets"]["practical-context-boundaries"] >= 24
    assert report["counts"]["datasets"]["practical-lexical-natural"] >= 44
    assert report["counts"]["datasets"]["practical-contextual-grammar"] >= 12
    assert report["counts"]["datasets"]["practical-tsya-contextual"] >= 35
    assert report["counts"]["datasets"]["practical-verb-valency"] >= 25
    assert report["counts"]["datasets"]["practical-subordinate-boundaries"] >= 39
    assert report["counts"]["datasets"]["practical-morph-paradigms"] >= 14
    assert report["counts"]["datasets"]["practical-compound-cardinal-roles"] >= 11
    assert report["counts"]["datasets"]["practical-subject-role-boundaries"] >= 16
    assert report["counts"]["datasets"]["practical-shared-head-coordination"] >= 15
    assert report["counts"]["datasets"]["practical-foreign-agreement-bridges"] >= 6
    assert report["counts"]["datasets"]["practical-prepositional-role-boundaries"] >= 14
    assert report["counts"]["datasets"]["practical-technical-reference-boundaries"] >= 22
    assert report["counts"]["datasets"]["practical-sentence-spacing-boundaries"] >= 24
    assert report["counts"]["datasets"]["practical-resultative-coordination-boundaries"] >= 12
    assert report["counts"]["datasets"]["practical-clause-coordination-role-boundaries"] >= 9
    assert report["counts"]["datasets"]["practical-clitic-to-boundaries"] >= 33
    assert report["counts"]["datasets"]["practical-indefinite-personal-roles"] >= 11
    assert report["counts"]["datasets"]["practical-secondary-case-government"] >= 11
    assert report["counts"]["datasets"]["practical-temporal-adjunct-roles"] >= 10
    assert report["counts"]["datasets"]["practical-temporal-adjunct-complements"] >= 10
    assert report["counts"]["datasets"]["practical-prepositional-quantity-composition"] >= 9
    assert report["counts"]["datasets"]["practical-concessive-clause-boundaries"] >= 13
    assert report["counts"]["datasets"]["practical-nested-initial-boundaries"] >= 6
    assert report["counts"]["datasets"]["practical-causal-indefinite-boundaries"] >= 10
    assert report["counts"]["datasets"]["practical-compound-initial-boundaries"] >= 14
    assert report["counts"]["domains"]["grammar"] >= 422
    assert report["counts"]["domains"]["orthography"] >= 440
    assert report["counts"]["domains"]["punctuation"] >= 259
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
        no_deduplicate_documents=True,
    )

    assert "--no-deduplicate-documents" not in observational
    assert "--no-deduplicate-documents" in gated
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


@pytest.mark.parametrize(
    ("returncode", "payload", "gated", "expected_status"),
    [
        (0, None, False, "execution_failed"),
        (0, "{bad json", False, "execution_failed"),
        (2, None, True, "execution_failed"),
        (0, {"examples": 1, "source_diagnostics": 1, "target_diagnostics": 0,
             "gate": {"enabled": False, "passed": True}}, False, "ok"),
        (2, {"examples": 1, "source_diagnostics": 0, "target_diagnostics": 1,
             "gate": {"enabled": True, "passed": False}}, True, "quality_gate_failed"),
        (0, {"examples": 1, "source_diagnostics": 0, "target_diagnostics": 0,
             "gate": {"enabled": False, "passed": True}}, True, "execution_failed"),
        (0, {"examples": 0, "source_diagnostics": 0, "target_diagnostics": 0,
             "gate": {"enabled": False, "passed": True}}, False, "execution_failed"),
    ],
)
def test_quality_runner_requires_fresh_consistent_report(
    tmp_path: Path, monkeypatch, returncode, payload, gated, expected_status
) -> None:
    import subprocess
    from scripts.eval.suite_orchestration import runner

    write_jsonl(tmp_path / "fixture.jsonl", [record("one", "Текст.")])
    (tmp_path / "gate.json").write_text("{}")
    manifest = load_manifest(write_manifest(tmp_path, [
        {"name": "slice", "path": "fixture.jsonl", "categories": ["practical"],
         "min_records": 1, "quality": {"gate_config": "gate.json"}}
    ]), tmp_path)
    reports = tmp_path / "reports"
    reports.mkdir()
    old_report = reports / "slice.json"
    old_report.write_text('{"examples":999}')

    def fake_run(command, **kwargs):
        if payload is not None:
            output = Path(command[command.index("--output") + 1])
            output.write_text(payload if isinstance(payload, str) else json.dumps(payload))
        return subprocess.CompletedProcess(command, returncode, "", "")

    monkeypatch.setattr(runner.subprocess, "run", fake_run)
    result = runner.run_quality_suite(
        manifest, reports_dir=reports, checker_bin=None, rules=tmp_path,
        morph_lexicon=None, quality_gates=gated,
    )
    item = result["slices"][0]
    assert item["status"] == expected_status
    assert result["passed"] == (expected_status == "ok")
    if expected_status == "execution_failed":
        assert "report" not in item
        assert "examples" not in item
        assert json.loads(old_report.read_text()) == {"examples": 999}
    else:
        assert item["examples"] == 1
        assert json.loads(old_report.read_text()) == payload


@pytest.mark.parametrize("name", ["../escape", "nested/name", "/absolute", "..", "a\\b"])
def test_manifest_rejects_unsafe_report_names(tmp_path: Path, name: str) -> None:
    write_jsonl(tmp_path / "fixture.jsonl", [record("one", "Текст.")])
    path = write_manifest(tmp_path, [
        {"name": name, "path": "fixture.jsonl", "categories": ["practical"]}
    ])
    with pytest.raises(ManifestError, match="safe report filename"):
        load_manifest(path, tmp_path)


def test_parallel_quality_runner_isolates_failures_and_preserves_order(tmp_path: Path, monkeypatch) -> None:
    import subprocess
    import threading
    from scripts.eval.suite_orchestration import runner

    slices = []
    for name in ("a-fail", "b-ok", "c-ok", "d-skip"):
        path = tmp_path / f"{name}.jsonl"
        write_jsonl(path, [record(name, f"Текст {name}.")])
        slices.append({"name": name, "path": path.name, "categories": ["practical"],
                       "quality": {"enabled": name != "d-skip"}})
    manifest = load_manifest(write_manifest(tmp_path, slices), tmp_path)
    reports = tmp_path / "reports"
    reports.mkdir()
    (reports / "a-fail.json").write_text('{"old":true}')
    barrier = threading.Barrier(2, timeout=5)
    lock = threading.Lock()
    active = 0
    peak = 0
    staging_paths = set()

    def fake_run(command, **kwargs):
        nonlocal active, peak
        source = Path(command[command.index("--input") + 1]).stem
        output = Path(command[command.index("--output") + 1])
        with lock:
            active += 1
            peak = max(peak, active)
            assert output not in staging_paths
            staging_paths.add(output)
        try:
            if source in {"a-fail", "b-ok"}:
                barrier.wait()
            if source == "a-fail":
                raise OSError("synthetic checker launch failure")
            assert source in {"b-ok", "c-ok"}
            output.write_text(json.dumps({"examples": 1, "source_diagnostics": 0,
                                          "target_diagnostics": 0, "gate": {"enabled": False}}))
            return subprocess.CompletedProcess(command, 0, "", "")
        finally:
            with lock:
                active -= 1

    monkeypatch.setattr(runner.subprocess, "run", fake_run)
    result = runner.run_quality_suite(
        manifest, reports_dir=reports, checker_bin=tmp_path / "checker",
        rules=tmp_path, morph_lexicon=None, quality_gates=False, jobs=2,
    )
    assert peak == 2
    assert active == 0
    assert len(staging_paths) == 3
    assert not result["passed"]
    assert result["execution_failures"] == ["a-fail"]
    assert [(x["name"], x["status"]) for x in result["slices"]] == [
        ("a-fail", "execution_failed"), ("b-ok", "ok"),
        ("c-ok", "ok"), ("d-skip", "skipped"),
    ]
    assert json.loads((reports / "a-fail.json").read_text()) == {"old": True}
    assert sorted(p.name for p in reports.iterdir()) == ["a-fail.json", "b-ok.json", "c-ok.json"]


@pytest.mark.parametrize("jobs", [0, -1, True, 1.5])
def test_quality_runner_rejects_invalid_job_count(tmp_path: Path, jobs) -> None:
    from scripts.eval.suite_orchestration import runner

    with pytest.raises(ValueError, match="positive integer"):
        runner.run_quality_suite(None, reports_dir=tmp_path, checker_bin=None,
                                 rules=tmp_path, morph_lexicon=None, quality_gates=False, jobs=jobs)


def test_parallel_quality_runner_requires_compiled_checker(tmp_path: Path) -> None:
    from scripts.eval.suite_orchestration import runner

    with pytest.raises(ValueError, match="prebuilt"):
        runner.run_quality_suite(None, reports_dir=tmp_path, checker_bin=None,
                                 rules=tmp_path, morph_lexicon=None, quality_gates=False, jobs=2)
