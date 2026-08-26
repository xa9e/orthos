#!/usr/bin/env python3
"""Detect conflicting replacement-map entries before running the full suite.

The checker intentionally mirrors the currently implemented detector semantics:
``confusable_tokens`` and ``phrase_map`` normalize bad forms with Unicode
lowercasing, while ``case_sensitive_phrase_map`` keeps bad forms exact.  The
three kinds are compared within their own semantic class because token maps,
case-insensitive phrase maps, and case-sensitive phrase maps do not have
identical matching/replacement behavior.

Exit status is a bit mask: 1 = hard conflict, 2 = malformed mapping/config.
Harmless exact duplicates are reported but do not make the command fail.
"""

from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass
import json
from pathlib import Path
import re
import sys
from typing import Iterable, Sequence

SUPPORTED_KINDS = {
    "confusable_tokens": "token_case_insensitive",
    "phrase_map": "phrase_case_insensitive",
    "case_sensitive_phrase_map": "phrase_case_sensitive",
}
CASE_SENSITIVE_KINDS = {"case_sensitive_phrase_map"}

_RULE_RE = re.compile(r"^(?P<indent>\s*)-\s+id:\s*(?P<value>.*?)\s*$")
_DETECTOR_RE = re.compile(r"^(?P<indent>\s*)detector:\s*(?:#.*)?$")
_KIND_RE = re.compile(r"^(?P<indent>\s*)kind:\s*(?P<value>[^#]*?)\s*(?:#.*)?$")
_FORMS_RE = re.compile(r"^(?P<indent>\s*)forms:\s*(?P<value>.*?)\s*$")
_LIST_ITEM_RE = re.compile(r"^(?P<indent>\s*)-\s*(?P<value>.*?)\s*$")


@dataclass(frozen=True, order=True)
class MappingEntry:
    detector_kind: str
    normalized_bad: str
    bad: str
    replacement: str
    rule_id: str
    file_path: str
    line: int


@dataclass(frozen=True, order=True)
class PairFinding:
    detector_kind: str
    normalized_bad: str
    left: MappingEntry
    right: MappingEntry


@dataclass(frozen=True, order=True)
class MalformedMapping:
    detector_kind: str
    rule_id: str
    file_path: str
    line: int
    raw: str
    reason: str


@dataclass(frozen=True)
class ValidationReport:
    rules_root: str
    files_scanned: int
    mappings_scanned: int
    conflicts: tuple[PairFinding, ...]
    duplicates: tuple[PairFinding, ...]
    malformed: tuple[MalformedMapping, ...]

    @property
    def exit_status(self) -> int:
        return (1 if self.conflicts else 0) | (2 if self.malformed else 0)

    def as_json_dict(self) -> dict[str, object]:
        return {
            "rules_root": self.rules_root,
            "files_scanned": self.files_scanned,
            "mappings_scanned": self.mappings_scanned,
            "summary": {
                "conflicts": len(self.conflicts),
                "duplicates": len(self.duplicates),
                "malformed": len(self.malformed),
                "exit_status": self.exit_status,
            },
            "conflicts": [asdict(item) for item in self.conflicts],
            "duplicates": [asdict(item) for item in self.duplicates],
            "malformed": [asdict(item) for item in self.malformed],
        }


def _indent_width(indent: str) -> int:
    return len(indent.expandtabs(8))


def _plain_scalar(value: str) -> str:
    """Decode the small scalar subset used by rule ids/kinds/forms.

    Existing replacement maps use plain scalars.  Supporting simple quoted
    scalars makes temp/integration rules friendlier without pulling PyYAML into
    the developer-tool dependency set.
    """

    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] == "'":
        return value[1:-1].replace("''", "'")
    if len(value) >= 2 and value[0] == value[-1] == '"':
        try:
            decoded = json.loads(value)
        except json.JSONDecodeError:
            return value
        return decoded if isinstance(decoded, str) else value
    return value


def _normalize_bad(detector_kind: str, bad: str) -> str:
    if detector_kind in CASE_SENSITIVE_KINDS:
        return bad
    # Rust's lower_ru uses Unicode lowercase mapping rather than case folding.
    return bad.lower()


def _parse_mapping(
    *,
    detector_kind: str,
    rule_id: str,
    file_path: str,
    line: int,
    raw: str,
) -> tuple[MappingEntry | None, MalformedMapping | None]:
    value = _plain_scalar(raw)
    if "=>" not in value:
        return None, MalformedMapping(
            detector_kind, rule_id, file_path, line, raw, "missing '=>' separator"
        )
    bad, replacement = (part.strip() for part in value.split("=>", 1))
    if not bad:
        return None, MalformedMapping(
            detector_kind, rule_id, file_path, line, raw, "empty bad form"
        )
    if not replacement:
        return None, MalformedMapping(
            detector_kind, rule_id, file_path, line, raw, "empty replacement"
        )
    if detector_kind == "case_sensitive_phrase_map" and bad == replacement:
        return None, MalformedMapping(
            detector_kind,
            rule_id,
            file_path,
            line,
            raw,
            "case-sensitive detector ignores bad == replacement",
        )
    return (
        MappingEntry(
            detector_kind=detector_kind,
            normalized_bad=_normalize_bad(detector_kind, bad),
            bad=bad,
            replacement=replacement,
            rule_id=rule_id,
            file_path=file_path,
            line=line,
        ),
        None,
    )


def _scan_file(path: Path) -> tuple[list[MappingEntry], list[MalformedMapping]]:
    entries: list[MappingEntry] = []
    malformed: list[MalformedMapping] = []
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeError) as exc:
        malformed.append(
            MalformedMapping("<file>", "<unknown>", str(path), 0, "", f"cannot read file: {exc}")
        )
        return entries, malformed

    rule_id = "<unknown>"
    rule_indent = -1
    detector_indent: int | None = None
    detector_kind: str | None = None
    forms_indent: int | None = None

    for line_number, line in enumerate(lines, 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue

        rule_match = _RULE_RE.match(line)
        if rule_match:
            rule_id = _plain_scalar(rule_match.group("value")) or "<missing-id>"
            rule_indent = _indent_width(rule_match.group("indent"))
            detector_indent = None
            detector_kind = None
            forms_indent = None
            continue

        detector_match = _DETECTOR_RE.match(line)
        if detector_match:
            indent = _indent_width(detector_match.group("indent"))
            if indent > rule_indent:
                detector_indent = indent
                detector_kind = None
                forms_indent = None
            continue

        if detector_indent is None:
            continue

        kind_match = _KIND_RE.match(line)
        if kind_match and _indent_width(kind_match.group("indent")) > detector_indent:
            detector_kind = _plain_scalar(kind_match.group("value"))
            forms_indent = None
            continue

        forms_match = _FORMS_RE.match(line)
        if forms_match and _indent_width(forms_match.group("indent")) > detector_indent:
            if detector_kind not in SUPPORTED_KINDS:
                forms_indent = None
                continue
            forms_indent = _indent_width(forms_match.group("indent"))
            inline_value = forms_match.group("value").strip()
            if inline_value:
                malformed.append(
                    MalformedMapping(
                        detector_kind,
                        rule_id,
                        str(path),
                        line_number,
                        inline_value,
                        "forms must be a block list",
                    )
                )
                forms_indent = None
            continue

        if forms_indent is not None and detector_kind in SUPPORTED_KINDS:
            item_match = _LIST_ITEM_RE.match(line)
            if item_match and _indent_width(item_match.group("indent")) >= forms_indent:
                entry, problem = _parse_mapping(
                    detector_kind=detector_kind,
                    rule_id=rule_id,
                    file_path=str(path),
                    line=line_number,
                    raw=item_match.group("value"),
                )
                if entry is not None:
                    entries.append(entry)
                if problem is not None:
                    malformed.append(problem)
                continue

            current_indent = _indent_width(line[: len(line) - len(line.lstrip())])
            if current_indent <= forms_indent:
                forms_indent = None

    return entries, malformed


def _pair_findings(entries: Iterable[MappingEntry]) -> tuple[list[PairFinding], list[PairFinding]]:
    groups: dict[tuple[str, str], list[MappingEntry]] = {}
    for entry in entries:
        semantic_class = SUPPORTED_KINDS[entry.detector_kind]
        groups.setdefault((semantic_class, entry.normalized_bad), []).append(entry)

    conflicts: list[PairFinding] = []
    duplicates: list[PairFinding] = []
    for key in sorted(groups):
        group = sorted(groups[key])
        for index, left in enumerate(group):
            for right in group[index + 1 :]:
                # Semantic classes currently contain exactly one detector kind.
                kind = left.detector_kind if left.detector_kind == right.detector_kind else key[0]
                finding = PairFinding(kind, left.normalized_bad, left, right)
                if left.replacement != right.replacement:
                    conflicts.append(finding)
                elif left.rule_id != right.rule_id:
                    duplicates.append(finding)

    return sorted(conflicts), sorted(duplicates)


def analyze_rules(rules_root: Path) -> ValidationReport:
    if not rules_root.is_dir():
        problem = MalformedMapping(
            "<root>",
            "<none>",
            str(rules_root),
            0,
            "",
            "rules root does not exist or is not a directory",
        )
        return ValidationReport(
            rules_root=str(rules_root),
            files_scanned=0,
            mappings_scanned=0,
            conflicts=(),
            duplicates=(),
            malformed=(problem,),
        )

    paths = sorted(path for path in rules_root.rglob("*.yaml") if path.is_file())
    entries: list[MappingEntry] = []
    malformed: list[MalformedMapping] = []
    for path in paths:
        file_entries, file_malformed = _scan_file(path)
        entries.extend(file_entries)
        malformed.extend(file_malformed)

    conflicts, duplicates = _pair_findings(entries)
    return ValidationReport(
        rules_root=str(rules_root),
        files_scanned=len(paths),
        mappings_scanned=len(entries),
        conflicts=tuple(conflicts),
        duplicates=tuple(duplicates),
        malformed=tuple(sorted(malformed)),
    )


def _render_entry(label: str, entry: MappingEntry) -> str:
    return (
        f"    {label}: rule={entry.rule_id} file={entry.file_path}:{entry.line} "
        f"kind={entry.detector_kind} replacement={entry.replacement!r}"
    )


def render_human(report: ValidationReport) -> str:
    lines = [f"Replacement-map validation: {report.rules_root}"]
    if report.conflicts:
        lines.append(f"CONFLICTS ({len(report.conflicts)}):")
        for item in report.conflicts:
            lines.append(
                f"  - bad={item.normalized_bad!r} semantic_kind={item.detector_kind}"
            )
            lines.append(_render_entry("left", item.left))
            lines.append(_render_entry("right", item.right))
    else:
        lines.append("CONFLICTS (0)")

    if report.duplicates:
        lines.append(f"DUPLICATES ({len(report.duplicates)}):")
        for item in report.duplicates:
            lines.append(
                f"  - bad={item.normalized_bad!r} semantic_kind={item.detector_kind}"
            )
            lines.append(_render_entry("left", item.left))
            lines.append(_render_entry("right", item.right))
    else:
        lines.append("DUPLICATES (0)")

    if report.malformed:
        lines.append(f"MALFORMED ({len(report.malformed)}):")
        for item in report.malformed:
            lines.append(
                f"  - rule={item.rule_id} file={item.file_path}:{item.line} "
                f"kind={item.detector_kind} raw={item.raw!r}: {item.reason}"
            )
    else:
        lines.append("MALFORMED (0)")

    lines.append(
        "Summary: "
        f"files={report.files_scanned} mappings={report.mappings_scanned} "
        f"conflicts={len(report.conflicts)} duplicates={len(report.duplicates)} "
        f"malformed={len(report.malformed)} exit_status={report.exit_status}"
    )
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Detect collisions in replacement-map rule detectors.",
        epilog=(
            "Exit status is a bit mask: 1=hard conflict, 2=malformed mapping/config; "
            "exact duplicates are informational."
        ),
    )
    parser.add_argument(
        "--rules-root",
        type=Path,
        default=Path("rules"),
        help="rule tree to scan recursively (default: rules)",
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
    report = analyze_rules(args.rules_root)
    if args.json or args.format == "json":
        print(json.dumps(report.as_json_dict(), ensure_ascii=False, indent=2, sort_keys=True))
    else:
        print(render_human(report))
    return report.exit_status


if __name__ == "__main__":
    sys.exit(main())
