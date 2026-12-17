from __future__ import annotations

import hashlib
import json
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Mapping


class ManifestError(ValueError):
    """Raised when the suite manifest is structurally invalid."""


@dataclass(frozen=True)
class SliceConfig:
    name: str
    path: Path
    relative_path: str
    categories: tuple[str, ...]
    min_records: int
    quality: Mapping[str, Any]


@dataclass(frozen=True)
class SuiteManifest:
    name: str
    path: Path
    root: Path
    digest: str
    slices: tuple[SliceConfig, ...]
    structural_gates: Mapping[str, Any]


_ALLOWED_MODES = {"per-record", "isolated-batch", "batch"}
_ALLOWED_PROTOCOLS = {"jsonl", "legacy-lines"}
_ALLOWED_PROFILES = {"default", "chat", "strict", "typography-only", "grammar-research"}
_MAXIMUM_GATE_KEYS = {
    "max_malformed_records",
    "max_duplicate_id_groups",
    "max_duplicate_text_groups",
    "max_dirty_without_correction",
    "max_contradictory_clean_expectation",
    "max_missing_labels",
}
_MINIMUM_GATE_KEYS = {
    "min_total_records",
    "min_clean_records",
    "min_dirty_records",
}
_MINIMUM_MAPPING_GATE_KEYS = {
    "min_category_records",
    "min_dataset_records",
    "min_domain_records",
}


def _expect_non_negative_int(value: Any, context: str) -> int:
    if not isinstance(value, int) or isinstance(value, bool) or value < 0:
        raise ManifestError(f"{context} must be a non-negative integer")
    return value


def _expect_non_empty_string(value: Any, context: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise ManifestError(f"{context} must be a non-empty string")
    return value.strip()


def _repo_relative_path(root: Path, value: Any, context: str) -> tuple[str, Path]:
    text = _expect_non_empty_string(value, context).replace("\\", "/")
    candidate = Path(text)
    if candidate.is_absolute() or ".." in candidate.parts:
        raise ManifestError(f"{context} must be a repository-relative path without '..'")
    resolved = (root / candidate).resolve()
    try:
        resolved.relative_to(root.resolve())
    except ValueError as exc:
        raise ManifestError(f"{context} escapes repository root") from exc
    return candidate.as_posix(), resolved


def _validate_quality(
    root: Path,
    raw: Any,
    context: str,
    *,
    base: Mapping[str, Any] | None = None,
) -> dict[str, Any]:
    if raw is not None and not isinstance(raw, Mapping):
        raise ManifestError(f"{context} must be an object")
    quality = {
        "enabled": True,
        "profile": "strict",
        "mode": "isolated-batch",
        "isolated_protocol": "jsonl",
    }
    if base is not None:
        quality.update(base)
    if raw is not None:
        quality.update(raw)
    enabled = quality.get("enabled", True)
    if not isinstance(enabled, bool):
        raise ManifestError(f"{context}.enabled must be boolean")
    profile = quality.get("profile", "strict")
    if profile not in _ALLOWED_PROFILES:
        raise ManifestError(f"{context}.profile must be one of {sorted(_ALLOWED_PROFILES)}")
    mode = quality.get("mode", "isolated-batch")
    if mode not in _ALLOWED_MODES:
        raise ManifestError(f"{context}.mode must be one of {sorted(_ALLOWED_MODES)}")
    protocol = quality.get("isolated_protocol", "jsonl")
    if protocol not in _ALLOWED_PROTOCOLS:
        raise ManifestError(f"{context}.isolated_protocol must be one of {sorted(_ALLOWED_PROTOCOLS)}")
    normalized: dict[str, Any] = {
        "enabled": enabled,
        "profile": profile,
        "mode": mode,
        "isolated_protocol": protocol,
    }
    for key in ("gate_config", "audit_expectations", "morph_lexicon"):
        if key in quality and quality[key] is not None:
            relative, _ = _repo_relative_path(root, quality[key], f"{context}.{key}")
            normalized[key] = relative
    batch_size = quality.get("batch_size")
    if batch_size is not None:
        normalized["batch_size"] = _expect_non_negative_int(batch_size, f"{context}.batch_size")
        if normalized["batch_size"] == 0:
            raise ManifestError(f"{context}.batch_size must be greater than zero")
    return normalized


def _validate_structural_gates(raw: Any) -> dict[str, Any]:
    if not isinstance(raw, Mapping):
        raise ManifestError("structural_gates must be an object")
    unknown = sorted(set(raw) - _MAXIMUM_GATE_KEYS - _MINIMUM_GATE_KEYS - _MINIMUM_MAPPING_GATE_KEYS)
    if unknown:
        raise ManifestError(f"unknown structural_gates keys: {', '.join(unknown)}")
    gates: dict[str, Any] = {}
    for key in sorted(_MAXIMUM_GATE_KEYS | _MINIMUM_GATE_KEYS):
        if key in raw:
            gates[key] = _expect_non_negative_int(raw[key], f"structural_gates.{key}")
    for key in sorted(_MINIMUM_MAPPING_GATE_KEYS):
        if key not in raw:
            continue
        mapping = raw[key]
        if not isinstance(mapping, Mapping):
            raise ManifestError(f"structural_gates.{key} must be an object")
        normalized: dict[str, int] = {}
        for name, value in sorted(mapping.items()):
            label = _expect_non_empty_string(name, f"structural_gates.{key} key")
            normalized[label] = _expect_non_negative_int(value, f"structural_gates.{key}.{label}")
        gates[key] = normalized
    return gates


def load_manifest(path: Path, root: Path) -> SuiteManifest:
    path = path.resolve()
    root = root.resolve()
    try:
        raw_bytes = path.read_bytes()
    except OSError as exc:
        raise ManifestError(f"cannot read suite manifest {path}: {exc}") from exc
    try:
        payload = json.loads(raw_bytes)
    except json.JSONDecodeError as exc:
        raise ManifestError(f"invalid suite manifest JSON: {exc}") from exc
    if not isinstance(payload, Mapping):
        raise ManifestError("suite manifest must be a JSON object")
    if payload.get("schema_version") != 1:
        raise ManifestError("suite manifest schema_version must be 1")
    name = _expect_non_empty_string(payload.get("name"), "name")
    structural_gates = _validate_structural_gates(payload.get("structural_gates", {}))
    quality_defaults = _validate_quality(root, payload.get("quality_defaults"), "quality_defaults")
    raw_slices = payload.get("slices")
    if not isinstance(raw_slices, list) or not raw_slices:
        raise ManifestError("slices must be a non-empty array")

    slices: list[SliceConfig] = []
    seen_names: set[str] = set()
    seen_paths: set[str] = set()
    for index, raw in enumerate(raw_slices):
        context = f"slices[{index}]"
        if not isinstance(raw, Mapping):
            raise ManifestError(f"{context} must be an object")
        slice_name = _expect_non_empty_string(raw.get("name"), f"{context}.name")
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", slice_name):
            raise ManifestError(f"{context}.name must be a safe report filename component")
        if slice_name in seen_names:
            raise ManifestError(f"duplicate slice name: {slice_name}")
        seen_names.add(slice_name)
        relative_path, slice_path = _repo_relative_path(root, raw.get("path"), f"{context}.path")
        if relative_path in seen_paths:
            raise ManifestError(f"duplicate slice path: {relative_path}")
        seen_paths.add(relative_path)
        categories_raw = raw.get("categories", [])
        if not isinstance(categories_raw, list) or not categories_raw:
            raise ManifestError(f"{context}.categories must be a non-empty array")
        categories = tuple(sorted({_expect_non_empty_string(item, f"{context}.categories") for item in categories_raw}))
        min_records = _expect_non_negative_int(raw.get("min_records", 1), f"{context}.min_records")
        quality = _validate_quality(
            root,
            raw.get("quality"),
            f"{context}.quality",
            base=quality_defaults,
        )
        slices.append(
            SliceConfig(
                name=slice_name,
                path=slice_path,
                relative_path=relative_path,
                categories=categories,
                min_records=min_records,
                quality=quality,
            )
        )

    slices.sort(key=lambda item: item.name)
    return SuiteManifest(
        name=name,
        path=path,
        root=root,
        digest=hashlib.sha256(raw_bytes).hexdigest(),
        slices=tuple(slices),
        structural_gates=structural_gates,
    )
