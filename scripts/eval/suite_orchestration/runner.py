from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path
from typing import Any

from .manifest import SliceConfig, SuiteManifest


def _display_path(path: Path, root: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return path.as_posix()


def benchmark_command(
    manifest: SuiteManifest,
    slice_config: SliceConfig,
    report_path: Path,
    *,
    checker_bin: Path | None,
    rules: Path,
    morph_lexicon: Path | None,
    quality_gates: bool,
) -> list[str]:
    quality = slice_config.quality
    command = [
        sys.executable,
        str(manifest.root / "scripts/eval/benchmark_jsonl.py"),
        "--input",
        str(slice_config.path),
        "--rules",
        str(rules),
        "--profile",
        quality["profile"],
        "--mode",
        quality["mode"],
        "--output",
        str(report_path),
    ]
    if quality["mode"] == "isolated-batch":
        command += ["--isolated-protocol", quality["isolated_protocol"]]
    if "batch_size" in quality:
        command += ["--batch-size", str(quality["batch_size"])]
    if checker_bin is not None:
        command += ["--checker-bin", str(checker_bin)]
    selected_morph = morph_lexicon
    if selected_morph is None and quality.get("morph_lexicon"):
        selected_morph = manifest.root / quality["morph_lexicon"]
    if selected_morph is not None:
        command += ["--morph-lexicon", str(selected_morph)]
    if quality.get("audit_expectations"):
        command += ["--audit-expectations", str(manifest.root / quality["audit_expectations"])]
    if quality_gates and quality.get("gate_config"):
        command += ["--gate-config", str(manifest.root / quality["gate_config"])]
    return command


def _compact_report(report: dict[str, Any]) -> dict[str, Any]:
    gate = report.get("gate") or {}
    return {
        "examples": report.get("examples"),
        "source_diagnostics": report.get("source_diagnostics"),
        "target_diagnostics": report.get("target_diagnostics"),
        "benchmark_gate_enabled": bool(gate.get("enabled")),
        "benchmark_gate_passed": gate.get("passed") if gate.get("enabled") else None,
    }


def run_quality_suite(
    manifest: SuiteManifest,
    *,
    reports_dir: Path,
    checker_bin: Path | None,
    rules: Path,
    morph_lexicon: Path | None,
    quality_gates: bool,
) -> dict[str, Any]:
    reports_dir.mkdir(parents=True, exist_ok=True)
    results: list[dict[str, Any]] = []
    execution_failures: list[str] = []
    quality_gate_failures: list[str] = []

    for slice_config in manifest.slices:
        if not slice_config.quality.get("enabled", True):
            results.append({"name": slice_config.name, "status": "skipped"})
            continue
        report_path = reports_dir / f"{slice_config.name}.json"
        command = benchmark_command(
            manifest,
            slice_config,
            report_path,
            checker_bin=checker_bin,
            rules=rules,
            morph_lexicon=morph_lexicon,
            quality_gates=quality_gates,
        )
        completed = subprocess.run(
            command,
            cwd=manifest.root,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
        result: dict[str, Any] = {
            "name": slice_config.name,
            "report": _display_path(report_path, manifest.root),
            "status": "ok",
        }
        if report_path.is_file():
            try:
                report = json.loads(report_path.read_text(encoding="utf-8"))
            except (OSError, json.JSONDecodeError):
                report = None
            if isinstance(report, dict):
                result.update(_compact_report(report))
        if completed.returncode == 2 and quality_gates:
            result["status"] = "quality_gate_failed"
            quality_gate_failures.append(slice_config.name)
        elif completed.returncode != 0:
            result["status"] = "execution_failed"
            result["returncode"] = completed.returncode
            result["stderr_tail"] = completed.stderr.strip().splitlines()[-20:]
            execution_failures.append(slice_config.name)
        results.append(result)

    return {
        "enabled": True,
        "quality_gates_enabled": quality_gates,
        "observational_when_ungated": True,
        "passed": not execution_failures and (not quality_gates or not quality_gate_failures),
        "execution_failures": execution_failures,
        "quality_gate_failures": quality_gate_failures,
        "slices": results,
    }
