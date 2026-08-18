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


def test_machine_schema_is_valid_draft_2020_12() -> None:
    schema = json.loads(SCHEMA_PATH.read_text())
    Draft202012Validator.check_schema(schema)
    assert schema["$id"] == "urn:orthos:schema:machine:v1"
    assert schema["x-orthos-source"].endswith("/data/protocol/orthos-machine-v1.schema.json")


def test_actual_machine_info_validates_against_embedded_contract() -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    output = subprocess.run(
        [str(ROOT / "target/debug/orthos"), "machine-info"],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=True,
    )
    schema = json.loads(SCHEMA_PATH.read_text())
    definition_validator(schema, "machineInfo").validate(json.loads(output.stdout))


def test_representative_machine_rows_validate() -> None:
    schema = json.loads(SCHEMA_PATH.read_text())
    representatives = {
        "successResponse": {"version": 1, "id": "request-1", "issues": []},
        "errorResponse": {
            "version": 1,
            "id": None,
            "error": {"code": "invalid_json", "message": "bad request"},
        },
        "checkTreeRow": {
            "path": "a.md",
            "path_uri": "a.md",
            "content_sha256": "0" * 64,
            "issues": [],
        },
        "fixOutput": {
            "changed": False,
            "text": "clean",
            "source_sha256": "0" * 64,
            "result_sha256": "0" * 64,
            "applied_fixes": 0,
            "stages": 0,
            "stage_fixes": [],
            "skipped": [],
        },
        "fixTreeRow": {
            "path": "a.md",
            "path_uri": "a.md",
            "changed": False,
            "written": False,
            "source_sha256": "0" * 64,
            "result_sha256": "0" * 64,
            "applied_fixes": 0,
            "stages": 0,
            "stage_fixes": [],
            "skipped": [],
        },
    }
    for name, instance in representatives.items():
        definition_validator(schema, name).validate(instance)


def test_actual_machine_transport_outputs_validate_against_schema(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    binary = ROOT / "target/debug/orthos"
    morph = ROOT / "data/lexicon/demo_morph.tsv"
    schema = json.loads(SCHEMA_PATH.read_text())
    common = [
        "--no-config",
        "--profile",
        "strict",
        "--rule-id",
        "ru.typography.multiple_spaces",
        "--morph-lexicon",
        str(morph),
    ]
    text = "Текст  с пробелом."

    check_output = subprocess.run(
        [str(binary), "check", *common, "--format", "json"],
        cwd=tmp_path,
        input=text,
        text=True,
        capture_output=True,
        check=True,
    )
    check_value = json.loads(check_output.stdout)
    definition_validator(schema, "checkOutput").validate(check_value)
    assert check_value

    lines_output = subprocess.run(
        [str(binary), "check-lines", *common],
        cwd=tmp_path,
        input=f"{text}\n",
        text=True,
        capture_output=True,
        check=True,
    )
    line_value = json.loads(lines_output.stdout)
    definition_validator(schema, "checkLinesRow").validate(line_value)
    assert line_value == check_value

    request = {"version": 1, "id": "schema-roundtrip", "text": text}
    stream_output = subprocess.run(
        [str(binary), "check-jsonl", *common],
        cwd=tmp_path,
        input=json.dumps(request, ensure_ascii=False) + "\n",
        text=True,
        capture_output=True,
        check=True,
    )
    stream_value = json.loads(stream_output.stdout)
    definition_validator(schema, "successResponse").validate(stream_value)
    assert stream_value["id"] == request["id"]
    assert stream_value["issues"] == check_value

    document = tmp_path / "doc.md"
    document.write_text(text + "\n")
    tree_output = subprocess.run(
        [
            str(binary),
            "check-tree",
            *common,
            "--format",
            "jsonl",
            "--quiet",
            str(document),
        ],
        cwd=tmp_path,
        text=True,
        capture_output=True,
        check=True,
    )
    tree_value = json.loads(tree_output.stdout)
    definition_validator(schema, "checkTreeRow").validate(tree_value)
    assert tree_value["issues"] == check_value

    fix_output = subprocess.run(
        [
            str(binary),
            "fix-tree",
            *common,
            "--format",
            "jsonl",
            "--quiet",
            str(document),
        ],
        cwd=tmp_path,
        text=True,
        capture_output=True,
        check=True,
    )
    fix_value = json.loads(fix_output.stdout)
    definition_validator(schema, "fixTreeRow").validate(fix_value)
    assert fix_value["changed"] is True
    assert fix_value["written"] is False


def _rust_enum_variants(source: str, enum_name: str) -> list[str]:
    import re

    match = re.search(rf"pub enum {re.escape(enum_name)}\s*\{{(?P<body>.*?)\n\}}", source, re.S)
    assert match, f"missing Rust enum {enum_name}"
    variants = []
    for line in match.group("body").splitlines():
        token = line.strip().split("//", 1)[0].strip().rstrip(",")
        if token and token[0].isalpha() and token.replace("_", "").isalnum():
            variants.append(token)
    return variants


def _snake_case(name: str) -> str:
    import re

    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()


def test_proof_schema_enums_track_rust_model_exactly() -> None:
    schema = json.loads(SCHEMA_PATH.read_text())
    source = (ROOT / "src/syntax/proof/model.rs").read_text()
    pairs = {
        "ProofConfidence": "proofConfidence",
        "DiagnosticProofKind": "proofKind",
        "SuppressionReason": "suppressionReason",
    }
    for rust_name, schema_name in pairs.items():
        expected = [_snake_case(name) for name in _rust_enum_variants(source, rust_name)]
        assert schema["$defs"][schema_name]["enum"] == expected


def test_fix_skip_reason_schema_tracks_rust_model_exactly() -> None:
    schema = json.loads(SCHEMA_PATH.read_text())
    source = (ROOT / "src/fix/types.rs").read_text()
    expected = [_snake_case(name) for name in _rust_enum_variants(source, "FixSkipReason")]
    declared = schema["$defs"]["skippedFix"]["properties"]["reason"]["enum"]
    assert declared == expected


def test_rule_catalog_schema_enums_track_rust_model_exactly() -> None:
    schema = json.loads(SCHEMA_PATH.read_text())
    source = (ROOT / "src/corpus/model/enums.rs").read_text()
    pairs = {
        "Domain": "domain",
        "Severity": "severity",
        "RuleStatus": "ruleStatus",
        "Capability": "capability",
    }
    for rust_name, schema_name in pairs.items():
        expected = [_snake_case(name) for name in _rust_enum_variants(source, rust_name)]
        assert schema["$defs"][schema_name]["enum"] == expected


def test_only_intentionally_extensible_object_locations_are_open() -> None:
    schema = json.loads(SCHEMA_PATH.read_text())
    open_objects: set[str] = set()

    def walk(value: object, pointer: str = "") -> None:
        if isinstance(value, dict):
            if value.get("type") == "object" and "additionalProperties" not in value:
                open_objects.add(pointer)
            for key, child in value.items():
                escaped = key.replace("~", "~0").replace("/", "~1")
                walk(child, f"{pointer}/{escaped}")
        elif isinstance(value, list):
            for index, child in enumerate(value):
                walk(child, f"{pointer}/{index}")

    walk(schema)
    assert open_objects == {
        "/$defs/debugReport/properties/analysis",
        "/$defs/debugReport/properties/engine",
        "/$defs/debugReport/properties/language_model",
        "/$defs/explainRule/properties/detector",
    }
