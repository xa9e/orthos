"""Exercise partial obligations through the real benchmark CLI and JSON report."""

import json
from pathlib import Path
import subprocess
import sys

import pytest

ROOT = Path(__file__).resolve().parents[2]
BENCHMARK = ROOT / "scripts/eval/benchmark_jsonl.py"
ENFORCE = "--enforce-partial-rule-contract"
HIT = "ru.grammar.hit"
OTHER = "ru.grammar.other"


def run_benchmark(tmp_path, contract, *args, config=None):
    checker = tmp_path / "checker.py"
    checker.write_text(
        f"#!{sys.executable}\n"
        "import json, pathlib, sys\n"
        "text = pathlib.Path(sys.argv[2]).read_text(encoding='utf-8')\n"
        f"rule = {HIT!r} if text == 'dirty' else {OTHER!r}\n"
        "print(json.dumps([{'rule_id': rule}]))\n",
        encoding="utf-8",
    )
    checker.chmod(0o755)
    fixture = tmp_path / "input.jsonl"
    record = {
        "id": "annotated", "dataset": "test", "source_file": "fixture",
        "input": "dirty", "correction": "clean", "targets": ["clean"],
        "labels": ["grammar"], "metadata": {}, "edits": [],
    }
    fixture.write_text(
        json.dumps({**record, "expectations": contract}) + "\n"
        + json.dumps({**record, "id": "unannotated", "input": "clean"}) + "\n",
        encoding="utf-8",
    )
    output = tmp_path / "report.json"
    command = [sys.executable, str(BENCHMARK), "--input", str(fixture),
               "--checker-bin", str(checker), "--output", str(output), *args]
    if config is not None:
        path = tmp_path / "gate.json"
        path.write_text(json.dumps({"schema_version": 1, "enforce_partial_rule_contract": config}))
        command.extend(["--gate-config", str(path)])
    proc = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
    return proc, json.loads(output.read_text(encoding="utf-8")) if output.exists() else None


def test_partial_contract_allows_unrelated_diagnostics_and_unannotated_rows(tmp_path):
    proc, report = run_benchmark(tmp_path, {
        "input_must_trigger": [HIT], "input_must_not_trigger": [OTHER], "correction_silent_rules": [HIT],
    }, config=True)
    assert proc.returncode == 0, proc.stderr
    assert report["gate"]["enabled"] and report["gate"]["passed"]
    assert report["target_diagnostics"] == 2
    assert report["configuration"]["enforce_partial_rule_contract"]
    assert "matched=1/1 required hits=1/1 forbidden violations=0/2" in proc.stdout


@pytest.mark.parametrize(("key", "rule"), [
    ("input_must_trigger", OTHER),
    ("input_must_not_trigger", HIT),
    ("correction_silent_rules", OTHER),
])
def test_partial_contract_fails_for_each_kind_of_violation(tmp_path, key, rule):
    proc, report = run_benchmark(tmp_path, {key: [rule]}, ENFORCE, config=False)
    assert proc.returncode == 2, proc.stderr
    assert "partial_rule_contract.failed_obligations=1" in proc.stderr
    assert f"annotated: {key} {rule}" in proc.stdout
    assert report["partial_rule_contract"]["failures"] == [
        {"id": "annotated", "rule_id": rule, "obligation": key}
    ]


def test_partial_contract_is_observational_by_default(tmp_path):
    proc, report = run_benchmark(tmp_path, {"input_must_trigger": [OTHER]})
    assert proc.returncode == 0, proc.stderr
    assert not report["gate"]["enabled"]
    assert report["partial_rule_contract"]["required_rule_hits"] == 0


def test_partial_contract_gate_requires_nonempty_annotations(tmp_path):
    proc, report = run_benchmark(tmp_path, {"input_must_trigger": []}, ENFORCE)
    assert proc.returncode == 2, proc.stderr
    assert report["partial_rule_contract"] is None
    assert "partial_rule_contract.failed_obligations unavailable" in proc.stderr


def test_partial_contract_gate_rejects_nonboolean_config(tmp_path):
    proc, report = run_benchmark(tmp_path, {}, config="false")
    assert proc.returncode == 1
    assert "must be a JSON boolean" in proc.stderr
    assert report is None
