import hashlib
import json
import re
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REGISTRY = ROOT / "data/dataset-registry.json"
EVAL_FIXTURES = ROOT / "testdata/fixtures/eval"


def load_jsonl(path: Path) -> list[dict]:
    records = []
    for line_number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip():
            continue
        payload = json.loads(line)
        assert isinstance(payload, dict), f"{path}:{line_number}: record must be a JSON object"
        records.append(payload)
    return records


def rule_domain(rule_id: str) -> str:
    if ".punctuation." in rule_id:
        return "punctuation"
    if ".orthography." in rule_id or ".typography." in rule_id:
        return "orthography"
    if ".grammar." in rule_id or ".syntax." in rule_id:
        return "grammar"
    if ".style." in rule_id:
        return "style"
    return "unknown"


def test_dataset_registry_has_reproducible_orchestration_metadata() -> None:
    payload = json.loads(REGISTRY.read_text(encoding="utf-8"))
    assert payload["schema_version"] == 1
    assert payload["generated_outputs_are_local_only_by_default"] is True
    datasets = payload["datasets"]
    assert isinstance(datasets, list) and datasets

    required = {
        "name",
        "expected_local_archive_name",
        "source_name",
        "source_url",
        "license_usage_status",
        "importer_command",
        "normalized_output_path",
        "recommended_benchmark_mode",
        "observed_external_record_count",
        "fixture_record_count",
        "known_limitations",
    }
    names: set[str] = set()
    outputs: set[str] = set()
    for dataset in datasets:
        missing = sorted(required - set(dataset))
        assert not missing, f"dataset registry entry is missing fields: {missing}"

        name = dataset["name"]
        assert isinstance(name, str) and name.strip()
        assert name not in names, f"duplicate dataset name: {name}"
        names.add(name)

        source_url = dataset["source_url"]
        assert isinstance(source_url, str) and source_url.startswith(("https://", "local-manifest://"))
        assert isinstance(dataset["source_name"], str) and dataset["source_name"].strip()
        assert isinstance(dataset["license_usage_status"], str) and dataset["license_usage_status"].strip()
        assert isinstance(dataset["expected_local_archive_name"], str) and dataset["expected_local_archive_name"].strip()

        command = dataset["importer_command"]
        assert isinstance(command, list) and len(command) >= 6
        assert command[0] in {"python", "python3"}
        importer = ROOT / command[1]
        assert importer.is_file(), f"registered importer does not exist: {command[1]}"
        assert "{input}" in command, f"{name}: importer command does not expose {{input}}"
        assert "{output}" in command, f"{name}: importer command does not expose {{output}}"

        output = dataset["normalized_output_path"]
        assert isinstance(output, str) and output.startswith("data/eval/") and output.endswith(".jsonl")
        assert output not in outputs, f"duplicate normalized output path: {output}"
        outputs.add(output)
        assert dataset["recommended_benchmark_mode"] in {"per-record", "isolated-batch", "batch"}

        observed_count = dataset["observed_external_record_count"]
        assert observed_count is None or (
            isinstance(observed_count, int)
            and not isinstance(observed_count, bool)
            and observed_count >= 0
        )
        fixture_count = dataset["fixture_record_count"]
        assert isinstance(fixture_count, int) and not isinstance(fixture_count, bool)
        assert fixture_count >= 0
        limitations = dataset["known_limitations"]
        assert isinstance(limitations, list) and limitations
        assert all(isinstance(item, str) and item.strip() for item in limitations)


def test_release_gate_configs_match_their_versioned_corpora() -> None:
    configs = sorted(EVAL_FIXTURES.glob("*.release-gate.json"))
    assert configs, "expected at least one version-controlled evaluation release gate"

    for config_path in configs:
        corpus_path = config_path.with_name(config_path.name.removesuffix(".release-gate.json") + ".jsonl")
        assert corpus_path.is_file(), f"{config_path}: matching JSONL corpus is missing"
        config = json.loads(config_path.read_text(encoding="utf-8"))
        records = load_jsonl(corpus_path)
        assert records, f"{corpus_path}: release-gated corpus must not be empty"

        digest = hashlib.sha256(corpus_path.read_bytes()).hexdigest()
        assert config["dataset_sha256"] == digest, (
            f"{config_path}: dataset_sha256 is stale for {corpus_path.name}"
        )
        assert config.get("schema_version") == 1
        assert config.get("expected_profile") in {"default", "chat", "strict", "typography-only", "grammar-research"}
        assert config.get("expected_mode") in {"per-record", "isolated-batch", "batch"}
        assert config.get("expected_isolated_protocol") in {"jsonl", "legacy-lines"}

        ids = [record.get("id") for record in records]
        assert all(isinstance(record_id, str) and record_id for record_id in ids)
        assert len(ids) == len(set(ids)), f"{corpus_path}: duplicate record ids"
        assert len(records) >= config.get("min_examples", 0)
        dirty_count = sum(record.get("input") != record.get("correction") for record in records)
        assert dirty_count >= config.get("min_dirty_examples", 0)

        expected_by_domain: Counter[str] = Counter()
        expected_by_rule: Counter[str] = Counter()
        for record in records:
            assert isinstance(record.get("dataset"), str) and record["dataset"]
            assert isinstance(record.get("source_file"), str) and record["source_file"]
            assert isinstance(record.get("input"), str)
            assert isinstance(record.get("correction"), str)
            targets = record.get("targets")
            assert isinstance(targets, list) and record["correction"] in targets
            metadata = record.get("metadata")
            assert isinstance(metadata, dict)
            if config.get("enforce_exact_expectations"):
                assert "expected_rule_ids" in metadata, f"{record['id']}: missing exact expectations"
            expected = metadata.get("expected_rule_ids", [])
            assert isinstance(expected, list)
            assert all(isinstance(rule_id, str) and rule_id for rule_id in expected)
            assert len(expected) == len(set(expected)), f"{record['id']}: duplicate expected rule ids"
            expected_by_rule.update(expected)
            expected_by_domain.update(rule_domain(rule_id) for rule_id in expected)

        for domain, thresholds in config.get("exact_domains", {}).items():
            floor = thresholds.get("min_expected_rule_occurrences", 0)
            assert expected_by_domain[domain] >= floor, (
                f"{config_path}: exact_domains.{domain} coverage floor exceeds corpus coverage"
            )
        for rule_id, thresholds in config.get("exact_rules", {}).items():
            floor = thresholds.get("min_expected_rule_occurrences", 0)
            assert expected_by_rule[rule_id] >= floor, (
                f"{config_path}: exact_rules.{rule_id} coverage floor exceeds corpus coverage"
            )


def test_practical_technical_clean_negatives_fixture_is_well_formed() -> None:
    path = EVAL_FIXTURES / "practical_technical_clean_negatives.jsonl"
    records = load_jsonl(path)
    expected_categories = {
        "api_http_json_rest_grpc",
        "rust_python_js_cpp",
        "linux_systemd",
        "docker_kubernetes",
        "cli_flags",
        "paths_files",
        "semver",
        "ip_ports_urls",
        "identifiers",
        "packages_libraries_products",
        "english_insertions",
        "numbers_abbreviations",
        "complex_technical_sentences",
    }
    expected_keys = {
        "id",
        "dataset",
        "source_file",
        "input",
        "correction",
        "targets",
        "edits",
        "labels",
        "category",
        "metadata",
    }

    assert 100 <= len(records) <= 180

    ids = [record.get("id") for record in records]
    assert all(isinstance(record_id, str) and record_id.startswith("practical-technical-clean-negative/") for record_id in ids)
    assert len(ids) == len(set(ids)), f"{path}: duplicate record ids"

    inputs = [record.get("input") for record in records]
    assert all(isinstance(text, str) and text.strip() for text in inputs)
    normalized_inputs = [" ".join(text.split()).casefold() for text in inputs]
    assert len(normalized_inputs) == len(set(normalized_inputs)), f"{path}: duplicate input texts"

    category_counts: Counter[str] = Counter()
    for record in records:
        assert set(record) == expected_keys, f"{record.get('id')}: unexpected fixture schema"
        assert record["dataset"] == "practical-technical-clean-negatives"
        assert record["source_file"] == "curated"
        assert record["input"] == record["correction"], f"{record['id']}: clean negative must be identity"
        assert record["targets"] == [record["correction"]]
        assert record["edits"] == []

        category = record["category"]
        assert category in expected_categories, f"{record['id']}: unknown category {category!r}"
        category_counts[category] += 1

        labels = record["labels"]
        assert isinstance(labels, list) and len(labels) == len(set(labels))
        assert {"technical", "clean-reference", "hard-negative", f"category:{category}"} <= set(labels)

        metadata = record["metadata"]
        assert metadata == {
            "curated": True,
            "clean_negative": True,
            "category": category,
            "expected_rule_ids": [],
        }

    assert set(category_counts) == expected_categories
    assert min(category_counts.values()) >= 8


def test_document_context_fixture_exercises_long_form_occurrence_contracts() -> None:
    fixture = EVAL_FIXTURES / "document_context_cases.jsonl"
    records = load_jsonl(fixture)

    assert 40 <= len(records) <= 80
    assert len({record["id"] for record in records}) == len(records)
    assert {record["metadata"]["document_type"] for record in records} >= {
        "readme",
        "release-notes",
        "bug-report",
        "technical-doc",
        "instructions",
    }

    dirty = [record for record in records if record["input"] != record["correction"]]
    clean = [record for record in records if record["input"] == record["correction"]]
    assert len(dirty) >= 20
    assert len(clean) >= 12
    assert all(len(record["input"]) >= 300 for record in records)
    assert all("\n\n" in record["input"] for record in records)

    duplicate_rule_records = 0
    distant_error_records = 0
    for record in records:
        metadata = record["metadata"]
        expected_issues = metadata["expected_issues"]
        assert metadata["span_unit"] == "utf8_bytes"
        assert record["correction"] in record["targets"]

        if record in clean:
            assert metadata["expected_auto_fix"] is False
            assert metadata["expected_rule_ids"] == []
            assert expected_issues == []
            continue

        assert metadata["expected_auto_fix"] is True
        assert len(expected_issues) >= 2
        expected_rule_ids = [
            issue["rule_ids_any_of"][0]
            for issue in expected_issues
        ]
        assert set(metadata["expected_rule_ids"]) == set(expected_rule_ids)
        if len(expected_rule_ids) > len(set(expected_rule_ids)):
            duplicate_rule_records += 1

        source = record["input"].encode("utf-8")
        rebuilt = source
        starts = []
        for issue in expected_issues:
            start = issue["start"]
            end = issue["end"]
            starts.append(start)
            assert 0 <= start < end <= len(source)
            assert issue["rule_ids_any_of"]
            assert len(issue["replacement_any_of"]) == 1
            assert source[start:end].decode("utf-8").strip()

        if max(starts) - min(starts) >= 300:
            distant_error_records += 1

        for issue in sorted(expected_issues, key=lambda item: item["start"], reverse=True):
            replacement = issue["replacement_any_of"][0].encode("utf-8")
            rebuilt = rebuilt[: issue["start"]] + replacement + rebuilt[issue["end"] :]
        assert rebuilt.decode("utf-8") == record["correction"]

    assert duplicate_rule_records >= 3
    assert distant_error_records >= 8

    # Gold edits stay in prose; Markdown/code/technical literals must survive intact.
    inline_code = re.compile(r"`[^`\n]+`")
    assert sum(len(inline_code.findall(record["input"])) for record in records) >= 60
    assert any("```" in record["input"] for record in records)
    assert any("https://" in record["input"] for record in records)
    assert any("--" in token for record in records for token in inline_code.findall(record["input"]))
    for record in records:
        assert inline_code.findall(record["input"]) == inline_code.findall(record["correction"])
