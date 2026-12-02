from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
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
    no_deduplicate_documents: bool = False,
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
    if no_deduplicate_documents:
        command.append("--no-deduplicate-documents")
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


def _run_slice(
    slice_config: SliceConfig,
    *,
    manifest: SuiteManifest,
    reports_dir: Path,
    checker_bin: Path | None,
    rules: Path,
    morph_lexicon: Path | None,
    quality_gates: bool,
    no_deduplicate_documents: bool = False,
) -> dict[str, Any]:
    if not slice_config.quality.get("enabled", True):
        return {"name": slice_config.name, "status": "skipped"}
    report_path = reports_dir / f"{slice_config.name}.json"
    # A successful exit is insufficient: a previous run's report must
    # never masquerade as evidence that this invocation succeeded.
    result: dict[str, Any] = {"name": slice_config.name, "status": "ok"}
    with tempfile.TemporaryDirectory(prefix=".slice-", dir=reports_dir) as staging:
        staged_report = Path(staging) / "report.json"
        command = benchmark_command(
            manifest,
            slice_config,
            staged_report,
            checker_bin=checker_bin,
            rules=rules,
            morph_lexicon=morph_lexicon,
            quality_gates=quality_gates,
            no_deduplicate_documents=no_deduplicate_documents,
        )
        try:
            completed = subprocess.run(
                command,
                cwd=manifest.root,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
        except OSError as exc:
            result.update(status="execution_failed", error=str(exc))
            return result

        try:
            report = json.loads(staged_report.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            report = None
        valid_report = (
            isinstance(report, dict)
            and type(report.get("examples")) is int
            and report["examples"] >= slice_config.min_records
            and type(report.get("source_diagnostics")) is int and report["source_diagnostics"] >= 0
            and type(report.get("target_diagnostics")) is int and report["target_diagnostics"] >= 0
            and isinstance(report.get("gate"), dict)
            and type(report["gate"].get("enabled")) is bool
        )
        expected_gate = quality_gates and bool(slice_config.quality.get("gate_config"))
        gate_consistent = valid_report and report["gate"]["enabled"] == expected_gate
        gate_failed = (
            gate_consistent
            and expected_gate
            and report["gate"].get("passed") is False
            and completed.returncode == 2
        )
        success = (
            gate_consistent
            and completed.returncode == 0
            and (not expected_gate or report["gate"].get("passed") is True)
        )
        if success or gate_failed:
            staged_report.replace(report_path)
            result["report"] = _display_path(report_path, manifest.root)
            result.update(_compact_report(report))
            if gate_failed:
                result["status"] = "quality_gate_failed"
        else:
            result["status"] = "execution_failed"
            result["returncode"] = completed.returncode
            result["stderr_tail"] = completed.stderr.strip().splitlines()[-20:]
            if not valid_report:
                result["error"] = "missing or invalid fresh benchmark report"
            elif not gate_consistent or completed.returncode == 0:
                result["error"] = "benchmark gate or exit status inconsistent with report"
    return result


def run_quality_suite(
    manifest: SuiteManifest,
    *,
    reports_dir: Path,
    checker_bin: Path | None,
    rules: Path,
    morph_lexicon: Path | None,
    quality_gates: bool,
    no_deduplicate_documents: bool = False,
    jobs: int = 1,
) -> dict[str, Any]:
    if type(jobs) is not int or jobs < 1:
        raise ValueError("jobs must be a positive integer")
    if jobs > 1 and checker_bin is None:
        raise ValueError("parallel suite requires a prebuilt --checker-bin")
    reports_dir.mkdir(parents=True, exist_ok=True)

    def execute(slice_config: SliceConfig) -> dict[str, Any]:
        try:
            return _run_slice(
                slice_config, manifest=manifest, reports_dir=reports_dir,
                checker_bin=checker_bin, rules=rules, morph_lexicon=morph_lexicon,
                quality_gates=quality_gates, no_deduplicate_documents=no_deduplicate_documents,
            )
        except OSError as exc:
            return {"name": slice_config.name, "status": "execution_failed", "error": str(exc)}

    # Each slice owns its staging directory and report. map preserves manifest
    # order even when workers finish out of order.
    if jobs == 1:
        results = [execute(slice_config) for slice_config in manifest.slices]
    else:
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            results = list(pool.map(execute, manifest.slices))
    execution_failures = [r["name"] for r in results if r["status"] == "execution_failed"]
    quality_gate_failures = [r["name"] for r in results if r["status"] == "quality_gate_failed"]

    return {
        "enabled": True,
        "quality_gates_enabled": quality_gates,
        "observational_when_ungated": True,
        "passed": not execution_failures and (not quality_gates or not quality_gate_failures),
        "execution_failures": execution_failures,
        "quality_gate_failures": quality_gate_failures,
        "slices": results,
    }
