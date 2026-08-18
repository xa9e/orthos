from __future__ import annotations

import json
import subprocess
from pathlib import Path

from jsonschema import Draft202012Validator


ROOT = Path(__file__).resolve().parents[1]
SCHEMA_PATH = ROOT / "data/protocol/orthos-machine-v1.schema.json"


def definition_validator(schema: dict, name: str) -> Draft202012Validator:
    return Draft202012Validator(
        {
            "$schema": schema["$schema"],
            "$defs": schema["$defs"],
            "$ref": f"#/$defs/{name}",
        }
    )


def test_operational_json_outputs_validate_against_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    morph = ROOT / "data/lexicon/demo_morph.tsv"
    schema = json.loads(SCHEMA_PATH.read_text())
    commands = {
        "morphStatus": [str(binary), "morph-status", "--format", "json", "--morph-lexicon", str(morph)],
        "doctorReport": [str(binary), "doctor", "--no-config", "--format", "json", "--morph-lexicon", str(morph)],
        "configStatus": [str(binary), "config-status", "--no-config", "--format", "json"],
    }
    for definition, command in commands.items():
        output = subprocess.run(command, cwd=tmp_path, text=True, capture_output=True, check=True)
        definition_validator(schema, definition).validate(json.loads(output.stdout))

def test_actual_protocol_error_response_validates_against_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    morph = ROOT / "data/lexicon/demo_morph.tsv"
    schema = json.loads(SCHEMA_PATH.read_text())
    output = subprocess.run(
        [
            str(binary),
            "check-jsonl",
            "--no-config",
            "--morph-lexicon",
            str(morph),
        ],
        cwd=tmp_path,
        input='{"version":2,"id":true,"text":"Текст."}\n',
        text=True,
        capture_output=True,
    )
    assert output.returncode == 1
    response = json.loads(output.stdout)
    definition_validator(schema, "errorResponse").validate(response)
    assert response["id"] is None
    assert response["error"]["code"] == "invalid_request"

def test_practical_fixture_diagnostics_all_validate_against_tree_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    morph = ROOT / "data/lexicon/demo_morph.tsv"
    schema = json.loads(SCHEMA_PATH.read_text())
    output = subprocess.run(
        [
            str(binary),
            "check-tree",
            "--no-config",
            "--profile",
            "strict",
            "--format",
            "jsonl",
            "--quiet",
            "--morph-lexicon",
            str(morph),
            str(ROOT / "testdata/fixtures/practical"),
            str(ROOT / "examples/bad.txt"),
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=True,
    )
    validator = definition_validator(schema, "checkTreeRow")
    rows = [json.loads(line) for line in output.stdout.splitlines()]
    assert rows
    issue_count = 0
    optional_issue_keys: set[str] = set()
    required = {"rule_id", "severity", "message", "span", "start", "end", "excerpt"}
    for row in rows:
        validator.validate(row)
        for issue in row["issues"]:
            issue_count += 1
            optional_issue_keys.update(set(issue) - required)
    assert issue_count >= 5
    assert optional_issue_keys, "fixture corpus should exercise optional diagnostic fields"

def test_actual_fix_json_output_validates_against_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    morph = ROOT / "data/lexicon/demo_morph.tsv"
    schema = json.loads(SCHEMA_PATH.read_text())
    output = subprocess.run(
        [
            str(binary), "fix", "--no-config", "--profile", "strict",
            "--format", "json", "--quiet", "--morph-lexicon", str(morph),
        ],
        cwd=tmp_path,
        input="Текст  с пробелом.\n",
        text=True,
        capture_output=True,
        check=True,
    )
    assert output.stderr == ""
    value = json.loads(output.stdout)
    definition_validator(schema, "fixOutput").validate(value)
    assert value["changed"] is True
    assert value["text"] == "Текст с пробелом.\n"


def test_plan_and_debug_execution_plan_validate_against_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    morph = ROOT / "data/lexicon/demo_morph.tsv"
    schema = json.loads(SCHEMA_PATH.read_text())
    validator = definition_validator(schema, "executionPlan")

    plan = subprocess.run(
        [str(binary), "plan", "--no-config", "--format", "json"],
        cwd=tmp_path,
        text=True,
        capture_output=True,
        check=True,
    )
    plan_value = json.loads(plan.stdout)
    validator.validate(plan_value)
    assert plan_value["selected_rule_count"] == len(plan_value["selected_rules"])
    assert plan_value["skipped_rule_count"] == len(plan_value["skipped_rules"])

    debug = subprocess.run(
        [
            str(binary), "debug", "--no-config", "--profile", "strict",
            "--morph-lexicon", str(morph),
        ],
        cwd=tmp_path,
        input="слово , тест.\n",
        text=True,
        capture_output=True,
        check=True,
    )
    debug_value = json.loads(debug.stdout)
    validator.validate(debug_value["execution_plan"])
    definition_validator(schema, "debugOutput").validate(debug_value)


def test_generated_project_config_validates_against_config_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    initialized = subprocess.run(
        [str(binary), "init"], cwd=tmp_path, text=True, capture_output=True, check=True
    )
    assert (tmp_path / ".orthos.yaml").is_file(), initialized.stdout

    status = subprocess.run(
        [str(binary), "config-status", "--format", "json"],
        cwd=tmp_path,
        text=True,
        capture_output=True,
        check=True,
    )
    value = json.loads(status.stdout)
    config_schema = json.loads((ROOT / "data/config/orthos-config.schema.json").read_text())
    Draft202012Validator(config_schema).validate(value["config"])

    machine_schema = json.loads(SCHEMA_PATH.read_text())
    definition_validator(machine_schema, "configStatus").validate(value)


def test_list_rules_json_validates_against_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    schema = json.loads(SCHEMA_PATH.read_text())
    output = subprocess.run(
        [str(binary), "list-rules", "--no-config", "--format", "json"],
        cwd=tmp_path,
        text=True,
        capture_output=True,
        check=True,
    )
    value = json.loads(output.stdout)
    definition_validator(schema, "ruleListOutput").validate(value)
    assert value


def test_explain_json_validates_against_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    schema = json.loads(SCHEMA_PATH.read_text())
    output = subprocess.run(
        [
            str(binary),
            "explain",
            "ru.punctuation.no_space_before_mark",
            "--format",
            "json",
        ],
        cwd=tmp_path,
        text=True,
        capture_output=True,
        check=True,
    )
    value = json.loads(output.stdout)
    definition_validator(schema, "explainOutput").validate(value)
    assert value["rule"]["id"] == "ru.punctuation.no_space_before_mark"


def test_requirement_failure_still_emits_schema_valid_status_report(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    morph = ROOT / "data/lexicon/demo_morph.tsv"
    schema = json.loads(SCHEMA_PATH.read_text())
    commands = {
        "morphStatus": [str(binary), "morph-status", "--format", "json", "--morph-lexicon", str(morph), "--require-production"],
        "doctorReport": [str(binary), "doctor", "--no-config", "--format", "json", "--morph-lexicon", str(morph), "--require-production"],
    }
    for definition, command in commands.items():
        output = subprocess.run(command, cwd=tmp_path, text=True, capture_output=True)
        assert output.returncode == 1
        assert output.stdout.strip(), definition
        assert "production morphology" in output.stderr.lower()
        definition_validator(schema, definition).validate(json.loads(output.stdout))
