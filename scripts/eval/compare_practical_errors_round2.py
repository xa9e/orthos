#!/usr/bin/env python3
"""Compare two pinned Orthos executables on round2 positive/clean corpora.

The comparator intentionally invokes the supplied executables directly. It
never runs Cargo and never supplies an external --rules directory, so a pinned
binary is evaluated with the rules embedded in that binary.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Mapping, Sequence

ROOT = Path(__file__).resolve().parents[2]


@dataclass(frozen=True)
class CorpusRecord:
    corpus: str
    index: int
    record_id: str
    input_text: str
    raw: Mapping[str, Any]

    @property
    def request_id(self) -> str:
        return f"{self.corpus}:{self.index}"


@dataclass(frozen=True)
class CheckerRun:
    issues_by_request: Mapping[str, tuple[Mapping[str, Any], ...]] | None
    failures: tuple[str, ...]


def _clean_rate(numerator: int, denominator: int) -> float | None:
    if denominator == 0:
        return None
    return round(numerator / denominator, 12)


def _delta(candidate: float | int | None, baseline: float | int | None) -> float | int | None:
    if candidate is None or baseline is None:
        return None
    value = candidate - baseline
    return round(value, 12) if isinstance(value, float) else value


def load_corpus(path: Path, corpus: str) -> list[CorpusRecord]:
    records: list[CorpusRecord] = []
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except OSError as exc:
        raise ValueError(f"cannot read {corpus} corpus {path}: {exc}") from exc

    for line_number, line in enumerate(lines, 1):
        if not line.strip():
            continue
        try:
            raw = json.loads(line)
        except json.JSONDecodeError as exc:
            raise ValueError(f"{path}:{line_number}: invalid JSON: {exc.msg}") from exc
        if not isinstance(raw, dict):
            raise ValueError(f"{path}:{line_number}: expected a JSON object")
        input_text = raw.get("input")
        if not isinstance(input_text, str):
            raise ValueError(f"{path}:{line_number}: field 'input' must be a string")
        record_id = raw.get("id")
        if not isinstance(record_id, str) or not record_id:
            record_id = f"{corpus}/{line_number}"
        records.append(
            CorpusRecord(
                corpus=corpus,
                index=len(records),
                record_id=record_id,
                input_text=input_text,
                raw=raw,
            )
        )
    return records


def _compact_stderr(stderr: str) -> str:
    lines = [line.strip() for line in stderr.splitlines() if line.strip()]
    if not lines:
        return ""
    compact = " | ".join(lines)
    return compact[:500]


def run_checker(checker: Path, records: Sequence[CorpusRecord], profile: str) -> CheckerRun:
    """Run one pinned executable once using the versioned check-jsonl protocol."""
    checker_command = str(checker.resolve()) if checker.exists() else str(checker)
    command = [checker_command, "check-jsonl", "--no-config", "--profile", profile]
    payload = "".join(
        json.dumps(
            {"version": 1, "id": record.request_id, "text": record.input_text},
            ensure_ascii=False,
            sort_keys=True,
        )
        + "\n"
        for record in records
    )
    try:
        proc = subprocess.run(
            command,
            cwd=ROOT,
            input=payload,
            text=True,
            capture_output=True,
            check=False,
        )
    except OSError as exc:
        return CheckerRun(None, (f"could not execute checker: {exc}",))

    if proc.returncode != 0:
        detail = _compact_stderr(proc.stderr)
        suffix = f"; stderr: {detail}" if detail else ""
        return CheckerRun(None, (f"checker exited with status {proc.returncode}{suffix}",))

    expected_ids = {record.request_id for record in records}
    parsed: dict[str, tuple[Mapping[str, Any], ...]] = {}
    failures: list[str] = []
    for output_line, line in enumerate(proc.stdout.splitlines(), 1):
        if not line.strip():
            continue
        try:
            response = json.loads(line)
        except json.JSONDecodeError:
            failures.append(f"protocol line {output_line}: invalid JSON")
            continue
        if not isinstance(response, dict):
            failures.append(f"protocol line {output_line}: response is not an object")
            continue
        request_id = response.get("id")
        if not isinstance(request_id, str) or request_id not in expected_ids:
            failures.append(f"protocol line {output_line}: unknown response id {request_id!r}")
            continue
        if request_id in parsed:
            failures.append(f"protocol line {output_line}: duplicate response id {request_id!r}")
            continue
        if "error" in response:
            failures.append(f"protocol response {request_id!r}: checker returned an error")
            continue
        issues = response.get("issues")
        if not isinstance(issues, list):
            failures.append(f"protocol response {request_id!r}: 'issues' is not an array")
            continue
        parsed[request_id] = tuple(issue for issue in issues if isinstance(issue, dict))

    missing = sorted(expected_ids - set(parsed))
    if missing:
        failures.append(f"protocol missing {len(missing)} response(s)")
    if failures:
        return CheckerRun(None, tuple(failures))
    return CheckerRun(parsed, ())


def _primary_target(record: CorpusRecord) -> str | None:
    correction = record.raw.get("correction")
    if isinstance(correction, str):
        return correction
    targets = record.raw.get("targets")
    if isinstance(targets, list) and targets and isinstance(targets[0], str):
        return targets[0]
    return None


def _metadata_allows_fix_evaluation(record: CorpusRecord) -> bool:
    metadata = record.raw.get("metadata")
    if not isinstance(metadata, Mapping):
        return False
    expected_auto_fix = metadata.get("expected_auto_fix")
    if expected_auto_fix is False:
        return False
    if expected_auto_fix is True:
        return True
    expected_issues = metadata.get("expected_issues")
    if not isinstance(expected_issues, list):
        return False
    return any(
        isinstance(issue, Mapping)
        and isinstance(issue.get("replacement_any_of"), list)
        and bool(issue.get("replacement_any_of"))
        for issue in expected_issues
    )


def _apply_diagnostic_replacements(text: str, issues: Sequence[Mapping[str, Any]]) -> str | None:
    """Apply non-overlapping diagnostic replacements using Orthos UTF-8 byte spans."""
    source = text.encode("utf-8")
    replacements: list[tuple[int, int, bytes]] = []
    for issue in issues:
        replacement = issue.get("replacement")
        span = issue.get("span")
        if not isinstance(replacement, str) or not isinstance(span, Mapping):
            continue
        start = span.get("start")
        end = span.get("end")
        if not isinstance(start, int) or isinstance(start, bool):
            return None
        if not isinstance(end, int) or isinstance(end, bool):
            return None
        if start < 0 or end < start or end > len(source):
            return None
        replacements.append((start, end, replacement.encode("utf-8")))

    replacements.sort(key=lambda item: (item[0], item[1]))
    previous_end = -1
    for start, end, _ in replacements:
        if start < previous_end:
            return None
        previous_end = end

    result = source
    for start, end, replacement in reversed(replacements):
        result = result[:start] + replacement + result[end:]
    try:
        return result.decode("utf-8")
    except UnicodeDecodeError:
        return None


def _detection_metrics(
    records: Sequence[CorpusRecord], run: CheckerRun
) -> tuple[int | None, float | None, int | None]:
    if run.issues_by_request is None:
        return None, None, None
    detections = sum(bool(run.issues_by_request[record.request_id]) for record in records)
    diagnostics = sum(len(run.issues_by_request[record.request_id]) for record in records)
    return detections, _clean_rate(detections, len(records)), diagnostics


def _fix_successes(records: Sequence[CorpusRecord], run: CheckerRun) -> tuple[int, int | None, float | None]:
    evaluable = [
        record
        for record in records
        if _metadata_allows_fix_evaluation(record) and _primary_target(record) is not None
    ]
    if not evaluable:
        return 0, None, None
    if run.issues_by_request is None:
        return len(evaluable), None, None

    successes = 0
    for record in evaluable:
        corrected = _apply_diagnostic_replacements(
            record.input_text,
            run.issues_by_request[record.request_id],
        )
        successes += corrected == _primary_target(record)
    return len(evaluable), successes, _clean_rate(successes, len(evaluable))


def overall_status(
    *,
    baseline_failures: int,
    candidate_failures: int,
    recall_delta: float | None,
    fp_delta: int | None,
    fix_success_delta: int | None,
) -> str:
    if baseline_failures or candidate_failures:
        return "error"
    assert recall_delta is not None and fp_delta is not None
    if recall_delta > 0 and fp_delta > 0:
        return "suspicious"
    if recall_delta < 0 or fp_delta > 0 or (fix_success_delta is not None and fix_success_delta < 0):
        return "regression"
    if recall_delta > 0 or fp_delta < 0 or (fix_success_delta is not None and fix_success_delta > 0):
        return "improvement"
    return "no_change"


def compare(
    baseline_checker: Path,
    candidate_checker: Path,
    positive_corpus: Path,
    clean_corpus: Path,
    *,
    profile: str = "default",
) -> dict[str, Any]:
    positive = load_corpus(positive_corpus, "positive")
    clean = load_corpus(clean_corpus, "clean")
    if not positive:
        raise ValueError("positive corpus contains no records")
    if not clean:
        raise ValueError("clean corpus contains no records")
    combined = [*positive, *clean]

    baseline_run = run_checker(baseline_checker, combined, profile)
    candidate_run = run_checker(candidate_checker, combined, profile)

    baseline_detected, baseline_recall, baseline_positive_diagnostics = _detection_metrics(positive, baseline_run)
    candidate_detected, candidate_recall, candidate_positive_diagnostics = _detection_metrics(positive, candidate_run)

    baseline_fp, _, baseline_fp_diagnostics = _detection_metrics(clean, baseline_run)
    candidate_fp, _, candidate_fp_diagnostics = _detection_metrics(clean, candidate_run)

    fix_evaluable, baseline_fix_successes, baseline_fix_rate = _fix_successes(positive, baseline_run)
    candidate_fix_evaluable, candidate_fix_successes, candidate_fix_rate = _fix_successes(positive, candidate_run)
    assert candidate_fix_evaluable == fix_evaluable

    recall_delta = _delta(candidate_recall, baseline_recall)
    fp_delta = _delta(candidate_fp, baseline_fp)
    fix_success_delta = _delta(candidate_fix_successes, baseline_fix_successes)
    status = overall_status(
        baseline_failures=int(bool(baseline_run.failures)),
        candidate_failures=int(bool(candidate_run.failures)),
        recall_delta=recall_delta,
        fp_delta=fp_delta,
        fix_success_delta=fix_success_delta,
    )

    return {
        "schema_version": 1,
        "baseline_checker": str(baseline_checker),
        "candidate_checker": str(candidate_checker),
        "positive_corpus": str(positive_corpus),
        "clean_corpus": str(clean_corpus),
        "profile": profile,
        "positive_records": len(positive),
        "positive_detections": {"baseline": baseline_detected, "candidate": candidate_detected},
        "positive_diagnostics": {
            "baseline": baseline_positive_diagnostics,
            "candidate": candidate_positive_diagnostics,
        },
        "recall": {"baseline": baseline_recall, "candidate": candidate_recall},
        "recall_delta": recall_delta,
        "clean_records": len(clean),
        "clean_false_positives": {"baseline": baseline_fp, "candidate": candidate_fp},
        "clean_false_positive_diagnostics": {
            "baseline": baseline_fp_diagnostics,
            "candidate": candidate_fp_diagnostics,
        },
        "fp_delta": fp_delta,
        "fp_diagnostic_delta": _delta(candidate_fp_diagnostics, baseline_fp_diagnostics),
        "fix_evaluable_records": fix_evaluable,
        "fix_successes": {"baseline": baseline_fix_successes, "candidate": candidate_fix_successes},
        "fix_success_rate": {"baseline": baseline_fix_rate, "candidate": candidate_fix_rate},
        "fix_success_delta": fix_success_delta,
        "fix_success_rate_delta": _delta(candidate_fix_rate, baseline_fix_rate),
        "fix_metric_basis": (
            "diagnostic replacements applied by UTF-8 byte span; reported only when metadata declares "
            "auto-fix/replacement expectations"
        ),
        "baseline_command_failures": int(bool(baseline_run.failures)),
        "candidate_command_failures": int(bool(candidate_run.failures)),
        "command_failure_details": {
            "baseline": list(baseline_run.failures),
            "candidate": list(candidate_run.failures),
        },
        "overall_status": status,
    }


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", nargs="?", type=Path, help="pinned baseline checker executable")
    parser.add_argument("candidate", nargs="?", type=Path, help="pinned candidate checker executable")
    parser.add_argument("positive", nargs="?", type=Path, help="positive round2 JSONL corpus")
    parser.add_argument("clean", nargs="?", type=Path, help="clean round2 JSONL corpus")
    parser.add_argument("--baseline-checker", "--baseline-bin", dest="baseline_flag", type=Path)
    parser.add_argument("--candidate-checker", "--candidate-bin", dest="candidate_flag", type=Path)
    parser.add_argument("--positive-corpus", dest="positive_flag", type=Path)
    parser.add_argument("--clean-corpus", dest="clean_flag", type=Path)
    parser.add_argument(
        "--profile",
        default="default",
        choices=("default", "chat", "strict", "typography-only", "grammar-research"),
    )
    parser.add_argument("--json-out", type=Path, help="also write the deterministic JSON summary to this path")
    return parser


def _select_path(parser: argparse.ArgumentParser, name: str, positional: Path | None, flagged: Path | None) -> Path:
    if positional is not None and flagged is not None and positional != flagged:
        parser.error(f"{name} supplied twice with different values")
    selected = flagged if flagged is not None else positional
    if selected is None:
        parser.error(f"missing {name}")
    return selected


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    baseline = _select_path(parser, "baseline checker", args.baseline, args.baseline_flag)
    candidate = _select_path(parser, "candidate checker", args.candidate, args.candidate_flag)
    positive = _select_path(parser, "positive corpus", args.positive, args.positive_flag)
    clean = _select_path(parser, "clean corpus", args.clean, args.clean_flag)
    try:
        summary = compare(baseline, candidate, positive, clean, profile=args.profile)
    except ValueError as exc:
        parser.error(str(exc))

    rendered = json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(rendered, encoding="utf-8")
    sys.stdout.write(rendered)
    if summary["overall_status"] == "error":
        return 1
    if summary["overall_status"] in {"regression", "suspicious"}:
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
