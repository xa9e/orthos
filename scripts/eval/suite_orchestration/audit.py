from __future__ import annotations

import hashlib
import json
import re
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any, Iterable, Mapping

from .manifest import SliceConfig, SuiteManifest

REQUIRED_KEYS = (
    "id",
    "dataset",
    "source_file",
    "input",
    "correction",
    "targets",
    "edits",
    "labels",
    "metadata",
)
RULE_ID_RE = re.compile(r"^[a-z]{2}\.([a-z0-9_-]+)\.")
DOMAIN_LABEL_ALIASES = {
    "grammar": "grammar",
    "syntax": "syntax",
    "morphology": "morphology",
    "orthography": "orthography",
    "spelling": "orthography",
    "punctuation": "punctuation",
    "typography": "typography",
    "style": "style",
}
DIRTY_LABELS = {"dirty", "technical-error", "error-injected"}
CLEAN_LABELS = {"clean-reference", "clean-control"}


def _sorted_counter(counter: Counter[str]) -> dict[str, int]:
    return {key: counter[key] for key in sorted(counter)}


def _location(slice_config: SliceConfig, line: int, record_id: Any = None) -> dict[str, Any]:
    out: dict[str, Any] = {
        "slice": slice_config.name,
        "path": slice_config.relative_path,
        "line": line,
    }
    if isinstance(record_id, str) and record_id:
        out["id"] = record_id
    return out


def _validate_record(record: Any) -> list[str]:
    if not isinstance(record, Mapping):
        return ["record must be a JSON object"]
    errors: list[str] = []
    missing = [key for key in REQUIRED_KEYS if key not in record]
    if missing:
        errors.append(f"missing keys: {', '.join(missing)}")
    for key in ("id", "dataset", "source_file", "input", "correction"):
        if key in record and not isinstance(record[key], str):
            errors.append(f"{key} must be a string")
    for key in ("id", "dataset", "source_file", "input"):
        if isinstance(record.get(key), str) and not record[key].strip():
            errors.append(f"{key} must be non-empty")
    for key in ("targets", "edits", "labels"):
        if key in record and not isinstance(record[key], list):
            errors.append(f"{key} must be a list")
    if isinstance(record.get("targets"), list) and not all(isinstance(item, str) for item in record["targets"]):
        errors.append("targets must contain only strings")
    if isinstance(record.get("labels"), list) and not all(isinstance(item, str) and item.strip() for item in record["labels"]):
        errors.append("labels must contain only non-empty strings")
    if "metadata" in record and not isinstance(record["metadata"], Mapping):
        errors.append("metadata must be an object")
    return errors


def _iter_rule_id_strings(value: Any) -> Iterable[str]:
    if isinstance(value, str):
        if RULE_ID_RE.match(value):
            yield value
        return
    if isinstance(value, Mapping):
        for key in sorted(value, key=str):
            yield from _iter_rule_id_strings(value[key])
        return
    if isinstance(value, (list, tuple)):
        for item in value:
            yield from _iter_rule_id_strings(item)


def _record_domains(record: Mapping[str, Any]) -> set[str]:
    domains: set[str] = set()
    for label in record.get("labels", []):
        if isinstance(label, str):
            alias = DOMAIN_LABEL_ALIASES.get(label.strip().casefold())
            if alias:
                domains.add(alias)
    for container_name in ("metadata", "expectations"):
        for rule_id in _iter_rule_id_strings(record.get(container_name)):
            match = RULE_ID_RE.match(rule_id)
            if match:
                domains.add(match.group(1))
    return domains


def _clean_expectation_reasons(record: Mapping[str, Any]) -> list[str]:
    reasons: list[str] = []
    metadata = record.get("metadata")
    if isinstance(metadata, Mapping):
        if "expected_rule_ids" in metadata and metadata.get("expected_rule_ids") == []:
            reasons.append("metadata.expected_rule_ids=[]")
        if metadata.get("expected_clean") is True:
            reasons.append("metadata.expected_clean=true")
        if metadata.get("clean") is True:
            reasons.append("metadata.clean=true")
    expectations = record.get("expectations")
    if isinstance(expectations, Mapping):
        if expectations.get("expected_clean") is True:
            reasons.append("expectations.expected_clean=true")
        if expectations.get("clean") is True:
            reasons.append("expectations.clean=true")
    labels = {label.strip().casefold() for label in record.get("labels", []) if isinstance(label, str)}
    for label in sorted(labels & CLEAN_LABELS):
        reasons.append(f"label:{label}")
    return reasons


def _dirty_evidence(record: Mapping[str, Any]) -> list[str]:
    evidence: list[str] = []
    input_text = record.get("input", "")
    correction = record.get("correction", "")
    if isinstance(correction, str) and correction.strip() and correction != input_text:
        evidence.append("correction_differs")
    targets = record.get("targets")
    if isinstance(targets, list) and any(isinstance(target, str) and target != input_text for target in targets):
        evidence.append("target_differs")
    edits = record.get("edits")
    if isinstance(edits, list) and edits:
        evidence.append("edits_present")
    metadata = record.get("metadata")
    if isinstance(metadata, Mapping):
        expected_rule_ids = metadata.get("expected_rule_ids")
        if isinstance(expected_rule_ids, list) and expected_rule_ids:
            evidence.append("expected_rule_ids_present")
    expectations = record.get("expectations")
    if isinstance(expectations, Mapping):
        must_trigger = expectations.get("input_must_trigger")
        if isinstance(must_trigger, list) and must_trigger:
            evidence.append("input_must_trigger_present")
    labels = {label.strip().casefold() for label in record.get("labels", []) if isinstance(label, str)}
    if labels & DIRTY_LABELS:
        evidence.append("dirty_label")
    return evidence


def _duplicate_groups(index: Mapping[str, list[dict[str, Any]]], *, text: bool = False) -> list[dict[str, Any]]:
    groups: list[dict[str, Any]] = []
    for value, locations in sorted(index.items(), key=lambda item: item[0]):
        if len(locations) < 2:
            continue
        group: dict[str, Any] = {"occurrences": locations}
        if text:
            group["text_sha256"] = hashlib.sha256(value.encode("utf-8")).hexdigest()
            group["text_preview"] = value[:160]
        else:
            group["id"] = value
        groups.append(group)
    return groups


def _gate_check(metric: str, actual: int, threshold: int, direction: str) -> dict[str, Any]:
    if direction == "min":
        passed = actual >= threshold
        requirement = f">={threshold}"
    else:
        passed = actual <= threshold
        requirement = f"<={threshold}"
    return {"metric": metric, "actual": actual, "requirement": requirement, "passed": passed}


def _structural_gate_report(
    manifest: SuiteManifest,
    totals: Mapping[str, int],
    counts: Mapping[str, Mapping[str, int]],
    findings: Mapping[str, Any],
    slices: list[dict[str, Any]],
) -> dict[str, Any]:
    checks: list[dict[str, Any]] = []
    for item in slices:
        checks.append(_gate_check(f"slice.{item['name']}.valid_records", item["valid_records"], item["min_records"], "min"))

    gates = manifest.structural_gates
    scalar_min = {
        "min_total_records": ("valid_records", totals["valid_records"]),
        "min_clean_records": ("clean_records", totals["clean_records"]),
        "min_dirty_records": ("dirty_records", totals["dirty_records"]),
    }
    for gate_key, (metric, actual) in scalar_min.items():
        if gate_key in gates:
            checks.append(_gate_check(metric, actual, gates[gate_key], "min"))

    mapped_min = {
        "min_category_records": "categories",
        "min_dataset_records": "datasets",
        "min_domain_records": "domains",
    }
    for gate_key, count_key in mapped_min.items():
        for name, threshold in gates.get(gate_key, {}).items():
            checks.append(_gate_check(f"{count_key}.{name}", counts[count_key].get(name, 0), threshold, "min"))

    scalar_max = {
        "max_malformed_records": ("malformed_records", totals["malformed_records"]),
        "max_duplicate_id_groups": ("duplicate_id_groups", len(findings["duplicate_ids"])),
        "max_duplicate_text_groups": ("duplicate_text_groups", len(findings["duplicate_texts"])),
        "max_dirty_without_correction": ("dirty_without_correction", len(findings["dirty_without_correction"])),
        "max_contradictory_clean_expectation": (
            "contradictory_clean_expectation",
            len(findings["contradictory_clean_expectation"]),
        ),
        "max_missing_labels": ("missing_labels", len(findings["missing_labels"])),
    }
    for gate_key, (metric, actual) in scalar_max.items():
        if gate_key in gates:
            checks.append(_gate_check(metric, actual, gates[gate_key], "max"))

    checks.sort(key=lambda item: item["metric"])
    failures = [check for check in checks if not check["passed"]]
    return {
        "kind": "structural",
        "passed": not failures,
        "checks": checks,
        "failure_metrics": [check["metric"] for check in failures],
    }


def audit_suite(manifest: SuiteManifest) -> dict[str, Any]:
    total_nonblank = 0
    valid_records = 0
    clean_records = 0
    dirty_records = 0
    dataset_counts: Counter[str] = Counter()
    domain_counts: Counter[str] = Counter()
    label_counts: Counter[str] = Counter()
    category_counts: Counter[str] = Counter()
    id_index: defaultdict[str, list[dict[str, Any]]] = defaultdict(list)
    text_index: defaultdict[str, list[dict[str, Any]]] = defaultdict(list)
    malformed: list[dict[str, Any]] = []
    missing_labels: list[dict[str, Any]] = []
    dirty_without_correction: list[dict[str, Any]] = []
    contradictory_clean: list[dict[str, Any]] = []
    slice_summaries: list[dict[str, Any]] = []

    for slice_config in manifest.slices:
        slice_nonblank = 0
        slice_valid = 0
        slice_clean = 0
        slice_dirty = 0
        slice_datasets: Counter[str] = Counter()
        slice_domains: Counter[str] = Counter()
        slice_labels: Counter[str] = Counter()
        if not slice_config.path.is_file():
            malformed.append({
                "slice": slice_config.name,
                "path": slice_config.relative_path,
                "line": 0,
                "error": "slice file does not exist",
            })
            slice_summaries.append({
                "name": slice_config.name,
                "path": slice_config.relative_path,
                "sha256": None,
                "categories": list(slice_config.categories),
                "min_records": slice_config.min_records,
                "total_records": 0,
                "valid_records": 0,
                "clean_records": 0,
                "dirty_records": 0,
                "counts": {"datasets": {}, "domains": {}, "labels": {}},
            })
            continue

        raw_bytes = slice_config.path.read_bytes()
        for line_number, raw_line_bytes in enumerate(raw_bytes.splitlines(), 1):
            if not raw_line_bytes.strip():
                continue
            total_nonblank += 1
            slice_nonblank += 1
            try:
                raw_line = raw_line_bytes.decode("utf-8")
            except UnicodeDecodeError as exc:
                malformed.append({
                    **_location(slice_config, line_number),
                    "error": f"invalid UTF-8: {exc}",
                })
                continue
            try:
                record = json.loads(raw_line)
            except json.JSONDecodeError as exc:
                malformed.append({
                    **_location(slice_config, line_number),
                    "error": f"invalid JSON: {exc.msg}",
                })
                continue

            if isinstance(record, Mapping) and ("labels" not in record or record.get("labels") == []):
                missing_labels.append(_location(slice_config, line_number, record.get("id")))
            validation_errors = _validate_record(record)
            if validation_errors:
                malformed.append({
                    **_location(slice_config, line_number, record.get("id") if isinstance(record, Mapping) else None),
                    "error": "; ".join(validation_errors),
                })
                continue

            assert isinstance(record, Mapping)
            valid_records += 1
            slice_valid += 1
            location = _location(slice_config, line_number, record["id"])
            id_index[record["id"]].append(location)
            text_index[record["input"]].append(location)
            dataset_counts[record["dataset"]] += 1
            slice_datasets[record["dataset"]] += 1
            for label in record["labels"]:
                label_counts[label] += 1
                slice_labels[label] += 1
            domains = _record_domains(record)
            for domain in domains:
                domain_counts[domain] += 1
                slice_domains[domain] += 1
            for category in slice_config.categories:
                category_counts[category] += 1

            dirty_evidence = _dirty_evidence(record)
            clean_reasons = _clean_expectation_reasons(record)
            if dirty_evidence:
                dirty_records += 1
                slice_dirty += 1
                if not record["correction"].strip():
                    dirty_without_correction.append({**location, "dirty_evidence": dirty_evidence})
                if clean_reasons:
                    contradictory_clean.append({
                        **location,
                        "clean_expectation": clean_reasons,
                        "dirty_evidence": dirty_evidence,
                    })
            else:
                clean_records += 1
                slice_clean += 1

        slice_summaries.append({
            "name": slice_config.name,
            "path": slice_config.relative_path,
            "sha256": hashlib.sha256(raw_bytes).hexdigest(),
            "categories": list(slice_config.categories),
            "min_records": slice_config.min_records,
            "total_records": slice_nonblank,
            "valid_records": slice_valid,
            "clean_records": slice_clean,
            "dirty_records": slice_dirty,
            "counts": {
                "datasets": _sorted_counter(slice_datasets),
                "domains": _sorted_counter(slice_domains),
                "labels": _sorted_counter(slice_labels),
            },
        })

    findings = {
        "duplicate_ids": _duplicate_groups(id_index),
        "duplicate_texts": _duplicate_groups(text_index, text=True),
        "malformed_records": malformed,
        "dirty_without_correction": dirty_without_correction,
        "contradictory_clean_expectation": contradictory_clean,
        "missing_labels": missing_labels,
    }
    totals = {
        "total_records": total_nonblank,
        "valid_records": valid_records,
        "malformed_records": len(malformed),
        "clean_records": clean_records,
        "dirty_records": dirty_records,
    }
    counts = {
        "datasets": _sorted_counter(dataset_counts),
        "domains": _sorted_counter(domain_counts),
        "labels": _sorted_counter(label_counts),
        "categories": _sorted_counter(category_counts),
    }
    structural_gate = _structural_gate_report(manifest, totals, counts, findings, slice_summaries)
    try:
        manifest_path = manifest.path.relative_to(manifest.root).as_posix()
    except ValueError:
        manifest_path = manifest.path.as_posix()
    return {
        "schema_version": 1,
        "suite": manifest.name,
        "manifest": manifest_path,
        "manifest_sha256": manifest.digest,
        "totals": totals,
        "counts": counts,
        "findings": findings,
        "slices": slice_summaries,
        "structural_gate": structural_gate,
    }
