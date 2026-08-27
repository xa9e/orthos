#!/usr/bin/env python3
"""Audit practical replacement maps for collisions and integration hazards.

This is intentionally layered on ``check_replacement_map_conflicts``: that
module remains the source of truth for parsing replacement-map detectors and
for detector-specific source normalization.  This tool narrows the scan to the
common/practical replacement-map directories and adds integration-oriented
counts and cross-map checks.

Exit status is a bit mask:
  1 = hard normalized-source conflict
  2 = malformed mapping/configuration
  4 = suspicious source/target chain

Exact duplicates and case-normalized collisions are informational because the
latter are expected for case-sensitive maps that spell out sentence-initial
variants explicitly.
"""

from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass
import json
from pathlib import Path
import sys
from typing import Sequence

try:
    from scripts.eval import check_replacement_map_conflicts as replacement_conflicts
except ModuleNotFoundError:  # direct ``python scripts/eval/...py`` invocation
    import check_replacement_map_conflicts as replacement_conflicts

TARGET_DIRS = ("85-common-errors", "86-practical-errors")
REQUIRED_TARGETS = {"85-common-errors"}


@dataclass(frozen=True, order=True)
class Count:
    name: str
    mappings: int


@dataclass(frozen=True, order=True)
class TargetCount:
    name: str
    present: bool
    files: int
    mappings: int


@dataclass(frozen=True, order=True)
class ExactDuplicate:
    semantic_class: str
    source: str
    target: str
    left: replacement_conflicts.MappingEntry
    right: replacement_conflicts.MappingEntry


@dataclass(frozen=True, order=True)
class CaseCollision:
    normalized_source: str
    entries: tuple[replacement_conflicts.MappingEntry, ...]


@dataclass(frozen=True, order=True)
class SourceTargetFinding:
    normalized_value: str
    source_entry: replacement_conflicts.MappingEntry
    target_entry: replacement_conflicts.MappingEntry


@dataclass(frozen=True)
class AuditReport:
    rules_root: str
    targets: tuple[TargetCount, ...]
    files_scanned: int
    mappings_scanned: int
    file_counts: tuple[Count, ...]
    rule_counts: tuple[Count, ...]
    exact_duplicates: tuple[ExactDuplicate, ...]
    conflicts: tuple[replacement_conflicts.PairFinding, ...]
    case_collisions: tuple[CaseCollision, ...]
    source_target_findings: tuple[SourceTargetFinding, ...]
    malformed: tuple[replacement_conflicts.MalformedMapping, ...]

    @property
    def exit_status(self) -> int:
        return (
            (1 if self.conflicts else 0)
            | (2 if self.malformed else 0)
            | (4 if self.source_target_findings else 0)
        )

    def as_json_dict(self) -> dict[str, object]:
        return {
            "rules_root": self.rules_root,
            "targets": [asdict(item) for item in self.targets],
            "files_scanned": self.files_scanned,
            "mappings_scanned": self.mappings_scanned,
            "counts": {
                "by_file": [asdict(item) for item in self.file_counts],
                "by_rule": [asdict(item) for item in self.rule_counts],
            },
            "summary": {
                "exact_duplicates": len(self.exact_duplicates),
                "conflicts": len(self.conflicts),
                "case_collisions": len(self.case_collisions),
                "source_target_findings": len(self.source_target_findings),
                "malformed": len(self.malformed),
                "exit_status": self.exit_status,
            },
            "exact_duplicates": [asdict(item) for item in self.exact_duplicates],
            "conflicts": [asdict(item) for item in self.conflicts],
            "case_collisions": [asdict(item) for item in self.case_collisions],
            "source_target_findings": [
                asdict(item) for item in self.source_target_findings
            ],
            "malformed": [asdict(item) for item in self.malformed],
        }


def _exact_duplicates(
    entries: Sequence[replacement_conflicts.MappingEntry],
) -> tuple[ExactDuplicate, ...]:
    groups: dict[
        tuple[str, str, str], list[replacement_conflicts.MappingEntry]
    ] = {}
    for entry in entries:
        semantic_class = replacement_conflicts.SUPPORTED_KINDS[entry.detector_kind]
        groups.setdefault((semantic_class, entry.bad, entry.replacement), []).append(entry)

    findings: list[ExactDuplicate] = []
    for (semantic_class, source, target), group in sorted(groups.items()):
        ordered = sorted(group)
        for index, left in enumerate(ordered):
            for right in ordered[index + 1 :]:
                findings.append(ExactDuplicate(semantic_class, source, target, left, right))
    return tuple(sorted(findings))


def _case_collisions(
    entries: Sequence[replacement_conflicts.MappingEntry],
) -> tuple[CaseCollision, ...]:
    groups: dict[str, list[replacement_conflicts.MappingEntry]] = {}
    for entry in entries:
        groups.setdefault(entry.bad.lower(), []).append(entry)

    findings = []
    for normalized_source, group in sorted(groups.items()):
        ordered = tuple(sorted(group))
        if len({entry.bad for entry in ordered}) > 1:
            findings.append(CaseCollision(normalized_source, ordered))
    return tuple(findings)


def _source_target_findings(
    entries: Sequence[replacement_conflicts.MappingEntry],
) -> tuple[SourceTargetFinding, ...]:
    by_source: dict[str, list[replacement_conflicts.MappingEntry]] = {}
    by_target: dict[str, list[replacement_conflicts.MappingEntry]] = {}
    for entry in entries:
        by_source.setdefault(entry.bad.lower(), []).append(entry)
        by_target.setdefault(entry.replacement.lower(), []).append(entry)

    findings: list[SourceTargetFinding] = []
    for normalized_value in sorted(by_source.keys() & by_target.keys()):
        for source_entry in sorted(by_source[normalized_value]):
            # A source that only differs from its own target by case is a
            # canonicalization variant, not a correction chain.
            if source_entry.replacement.lower() == normalized_value:
                continue
            for target_entry in sorted(by_target[normalized_value]):
                if source_entry == target_entry:
                    continue
                findings.append(
                    SourceTargetFinding(normalized_value, source_entry, target_entry)
                )
    return tuple(sorted(findings))


def analyze_practical_maps(rules_root: Path) -> AuditReport:
    entries: list[replacement_conflicts.MappingEntry] = []
    malformed: list[replacement_conflicts.MalformedMapping] = []
    target_counts: list[TargetCount] = []
    file_count_values: list[Count] = []

    if not rules_root.is_dir():
        malformed.append(
            replacement_conflicts.MalformedMapping(
                "<root>",
                "<none>",
                str(rules_root),
                0,
                "",
                "rules root does not exist or is not a directory",
            )
        )

    for target_name in TARGET_DIRS:
        target = rules_root / target_name
        if not target.is_dir():
            target_counts.append(TargetCount(target_name, False, 0, 0))
            if target_name in REQUIRED_TARGETS and rules_root.is_dir():
                malformed.append(
                    replacement_conflicts.MalformedMapping(
                        "<root>",
                        "<none>",
                        str(target),
                        0,
                        "",
                        "required audit target does not exist or is not a directory",
                    )
                )
            continue

        target_mappings = 0
        paths = sorted(path for path in target.rglob("*.yaml") if path.is_file())
        for path in paths:
            file_entries, file_malformed = replacement_conflicts._scan_file(path)
            entries.extend(file_entries)
            malformed.extend(file_malformed)
            target_mappings += len(file_entries)
            file_count_values.append(Count(str(path), len(file_entries)))
        target_counts.append(TargetCount(target_name, True, len(paths), target_mappings))

    conflicts, _normalized_duplicates = replacement_conflicts._pair_findings(entries)
    rule_totals: dict[str, int] = {}
    for entry in entries:
        rule_totals[entry.rule_id] = rule_totals.get(entry.rule_id, 0) + 1

    return AuditReport(
        rules_root=str(rules_root),
        targets=tuple(target_counts),
        files_scanned=sum(item.files for item in target_counts),
        mappings_scanned=len(entries),
        file_counts=tuple(sorted(file_count_values)),
        rule_counts=tuple(Count(name, count) for name, count in sorted(rule_totals.items())),
        exact_duplicates=_exact_duplicates(entries),
        conflicts=tuple(sorted(conflicts)),
        case_collisions=_case_collisions(entries),
        source_target_findings=_source_target_findings(entries),
        malformed=tuple(sorted(malformed)),
    )


def _entry_text(entry: replacement_conflicts.MappingEntry) -> str:
    return (
        f"rule={entry.rule_id} file={entry.file_path}:{entry.line} "
        f"kind={entry.detector_kind} {entry.bad!r}=>{entry.replacement!r}"
    )


def render_human(report: AuditReport) -> str:
    lines = [f"Practical replacement-map audit: {report.rules_root}", "Targets:"]
    for target in report.targets:
        state = "present" if target.present else "missing"
        lines.append(
            f"  - {target.name}: {state}, files={target.files}, mappings={target.mappings}"
        )

    lines.append(f"EXACT DUPLICATES ({len(report.exact_duplicates)}):")
    for item in report.exact_duplicates:
        lines.append(
            f"  - source={item.source!r} target={item.target!r} "
            f"semantic_class={item.semantic_class}"
        )
        lines.append(f"    left: {_entry_text(item.left)}")
        lines.append(f"    right: {_entry_text(item.right)}")

    lines.append(f"HARD CONFLICTS ({len(report.conflicts)}):")
    for item in report.conflicts:
        lines.append(
            f"  - normalized_source={item.normalized_bad!r} "
            f"semantic_kind={item.detector_kind}"
        )
        lines.append(f"    left: {_entry_text(item.left)}")
        lines.append(f"    right: {_entry_text(item.right)}")

    lines.append(f"CASE-NORMALIZED COLLISIONS ({len(report.case_collisions)}):")
    for item in report.case_collisions:
        lines.append(f"  - normalized_source={item.normalized_source!r}")
        for entry in item.entries:
            lines.append(f"    entry: {_entry_text(entry)}")

    lines.append(
        f"SUSPICIOUS SOURCE/TARGET CHAINS ({len(report.source_target_findings)}):"
    )
    for item in report.source_target_findings:
        lines.append(f"  - normalized_value={item.normalized_value!r}")
        lines.append(f"    erroneous-source: {_entry_text(item.source_entry)}")
        lines.append(f"    canonical-target-of: {_entry_text(item.target_entry)}")

    lines.append(f"MALFORMED ({len(report.malformed)}):")
    for item in report.malformed:
        lines.append(
            f"  - rule={item.rule_id} file={item.file_path}:{item.line} "
            f"kind={item.detector_kind} raw={item.raw!r}: {item.reason}"
        )

    lines.append("COUNTS BY FILE:")
    for item in report.file_counts:
        lines.append(f"  - {item.name}: {item.mappings}")
    lines.append("COUNTS BY RULE:")
    for item in report.rule_counts:
        lines.append(f"  - {item.name}: {item.mappings}")

    lines.append(
        "Summary: "
        f"files={report.files_scanned} mappings={report.mappings_scanned} "
        f"exact_duplicates={len(report.exact_duplicates)} "
        f"conflicts={len(report.conflicts)} "
        f"case_collisions={len(report.case_collisions)} "
        f"source_target_findings={len(report.source_target_findings)} "
        f"malformed={len(report.malformed)} exit_status={report.exit_status}"
    )
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Audit common/practical replacement maps for integration collisions.",
        epilog=(
            "Exit status bit mask: 1=hard normalized-source conflict, "
            "2=malformed/configuration, 4=suspicious source/target chain. "
            "Exact duplicates and case-normalized collisions are informational."
        ),
    )
    parser.add_argument(
        "--rules-root",
        type=Path,
        default=Path("rules"),
        help="rules root containing 85-common-errors and optional 86-practical-errors",
    )
    parser.add_argument(
        "--format",
        choices=("human", "json"),
        default="human",
        help="output format (default: human)",
    )
    parser.add_argument("--json", action="store_true", help="alias for --format json")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    report = analyze_practical_maps(args.rules_root)
    if args.json or args.format == "json":
        print(json.dumps(report.as_json_dict(), ensure_ascii=False, indent=2, sort_keys=True))
    else:
        print(render_human(report))
    return report.exit_status


if __name__ == "__main__":
    sys.exit(main())
