import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
BENCHMARK = ROOT / "scripts/eval/benchmark_jsonl.py"


def write_fixture(tmp: Path) -> tuple[Path, Path]:
    fixture = tmp / "fixture.jsonl"
    record = {
        "id": "exact-rule/1",
        "dataset": "exact-rule-fixture",
        "source_file": "fixture.txt",
        "input": "bad-hit text",
        "correction": "good text",
        "targets": ["good text"],
        "labels": ["grammar"],
        "edits": [],
        "metadata": {"expected_rule_ids": ["ru.grammar.test_gate"]},
    }
    fixture.write_text(json.dumps(record) + "\n", encoding="utf-8")
    checker = tmp / "checker.py"
    checker.write_text(
        "#!/usr/bin/env python3\n"
        "import json, pathlib, sys\n"
        "text = pathlib.Path(sys.argv[2]).read_text(encoding='utf-8')\n"
        "issues = [{'rule_id': 'ru.grammar.test_gate'}] if text == 'bad-hit text' else []\n"
        "print(json.dumps(issues))\n",
        encoding="utf-8",
    )
    checker.chmod(0o755)
    return fixture, checker


def run_gate(tmp: Path, config_payload: dict) -> tuple[subprocess.CompletedProcess[str], dict]:
    fixture, checker = write_fixture(tmp)
    config = tmp / "gate.json"
    config.write_text(json.dumps(config_payload), encoding="utf-8")
    report = tmp / "report.json"
    proc = subprocess.run(
        [
            sys.executable,
            str(BENCHMARK),
            "--input",
            str(fixture),
            "--checker-bin",
            str(checker),
            "--gate-config",
            str(config),
            "--output",
            str(report),
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
    )
    return proc, json.loads(report.read_text(encoding="utf-8"))


def test_exact_rule_gate_passes_and_report_records_dataset_digest() -> None:
    with TemporaryDirectory() as tmpdir:
        tmp = Path(tmpdir)
        fixture, _ = write_fixture(tmp)
        digest = hashlib.sha256(fixture.read_bytes()).hexdigest()
        proc, report = run_gate(
            tmp,
            {
                "schema_version": 1,
                "dataset_sha256": digest,
                "exact_rules": {
                    "ru.grammar.test_gate": {
                        "min_expected_rule_occurrences": 1,
                        "min_precision": 1.0,
                        "min_recall": 1.0,
                        "min_f0_5": 1.0,
                    }
                },
            },
        )
    assert proc.returncode == 0, proc.stderr
    assert report["configuration"]["dataset_sha256"] == digest
    by_rule = report["source_exact_rule_expectations"]["by_rule"]
    assert by_rule["ru.grammar.test_gate"]["rule_recall"] == 1.0
    metrics = {check["metric"] for check in report["gate"]["checks"]}
    assert "exact_rule.ru.grammar.test_gate.rule_precision" in metrics


def test_exact_rule_gate_fails_closed_when_required_rule_has_no_coverage() -> None:
    with TemporaryDirectory() as tmpdir:
        proc, report = run_gate(
            Path(tmpdir),
            {
                "schema_version": 1,
                "exact_rules": {
                    "ru.grammar.missing_rule": {
                        "min_expected_rule_occurrences": 1,
                        "min_recall": 1.0,
                    }
                },
            },
        )
    assert proc.returncode == 2
    failures = "\n".join(report["gate"]["failures"])
    assert "exact_rule.ru.grammar.missing_rule.expected_rule_occurrences unavailable" in failures
    assert "exact_rule.ru.grammar.missing_rule.rule_recall unavailable" in failures
