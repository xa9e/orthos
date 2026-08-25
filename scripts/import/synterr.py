#!/usr/bin/env python3
"""Import SyntErr v4 single-error pairs into Orthos diagnostic JSONL."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any, Iterable, Mapping

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import clean_text, find_member, make_record, unique_preserve_order, write_jsonl  # noqa: E402
from pair_alignment import single_contiguous_edit_span  # noqa: E402

DATASET = "synterr-v4"
ROOT = Path(__file__).resolve().parents[2]
DEFAULT_RULE_MAP = ROOT / "data/eval/mappings/synterr-to-orthos.json"
DEFAULT_MEMBER = "qwen_sft_v4.jsonl"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="SyntErr JSONL, directory, or archive")
    parser.add_argument("--output", required=True, type=Path, help="Output normalized JSONL")
    parser.add_argument("--rule-map", type=Path, default=DEFAULT_RULE_MAP)
    parser.add_argument("--rule", action="append", default=[], help="Keep only this SyntErr rule label; repeatable")
    parser.add_argument("--mapped-only", action="store_true", help="Keep only labels mapped to Orthos rule ids")
    parser.add_argument("--limit-per-rule", type=int, help="Optional deterministic row limit per SyntErr rule")
    parser.add_argument(
        "--max-local-edit-chars",
        type=int,
        default=80,
        help="Maximum contiguous edit width to expose as exact expected_issues (default: 80). Wider pairs remain paired examples without a claimed exact span.",
    )
    return parser.parse_args()


def load_rule_map(path: Path) -> dict[str, list[str]]:
    payload = json.loads(path.read_text(encoding="utf-8"))
    raw = payload.get("mappings", {})
    if not isinstance(raw, Mapping):
        raise ValueError(f"{path}: mappings must be an object")
    out: dict[str, list[str]] = {}
    for label, rule_ids in raw.items():
        if not isinstance(label, str) or not isinstance(rule_ids, list) or any(not isinstance(value, str) for value in rule_ids):
            raise ValueError(f"{path}: invalid mapping for {label!r}")
        out[label] = unique_preserve_order(rule_ids)
    return out


def input_jsonl(input_path: Path) -> tuple[str, Iterable[str]]:
    if input_path.is_file() and input_path.suffix.casefold() == ".jsonl":
        return input_path.name, input_path.read_text(encoding="utf-8-sig").splitlines()
    source_file, data = find_member(input_path, DEFAULT_MEMBER)
    return source_file, data.decode("utf-8-sig").splitlines()


def record_from_row(
    row: Mapping[str, Any],
    *,
    index: int,
    source_file: str,
    mapped_rules: list[str],
    max_local_edit_chars: int,
) -> dict[str, Any] | None:
    corrupted = str(row.get("src", ""))
    clean = str(row.get("tgt", ""))
    label = clean_text(row.get("rule"))
    if not corrupted.strip() or not clean.strip() or corrupted == clean or not label:
        return None
    alignment = single_contiguous_edit_span(corrupted, clean)
    local = alignment is not None and max(
        len(alignment.corrupted_fragment), len(alignment.replacement)
    ) <= max_local_edit_chars
    expected_issues: list[dict[str, Any]] = []
    edits: list[dict[str, Any]] = []
    if alignment is not None:
        edits.append(
            {
                "start": alignment.start,
                "end": alignment.end,
                "corrupted_fragment": alignment.corrupted_fragment,
                "replacement": alignment.replacement,
                "alignment": "local_contiguous" if local else "wide_contiguous",
            }
        )
    if local and alignment is not None:
        issue: dict[str, Any] = {
            "start": alignment.start,
            "end": alignment.end,
            "external_label": label,
            "generator": "synterr-v4",
        }
        if mapped_rules:
            issue["rule_ids_any_of"] = mapped_rules
        issue["replacement_any_of"] = [alignment.replacement]
        expected_issues.append(issue)
    return make_record(
        record_id=f"{DATASET}/{index}",
        dataset=DATASET,
        source_file=source_file,
        input_text=corrupted,
        correction=clean,
        targets=[clean],
        edits=edits,
        labels=[label],
        metadata={
            "synterr_rule": label,
            "paired_differential": True,
            "span_alignment": "local_contiguous" if local else "wide_contiguous",
            "span_unit": "utf8_bytes",
            "orthos_rule_mapping": mapped_rules,
            "expected_issues": expected_issues,
        },
    )


def iter_records(args: argparse.Namespace) -> Iterable[dict[str, Any]]:
    rule_map = load_rule_map(args.rule_map)
    selected = set(args.rule)
    source_file, lines = input_jsonl(args.input)
    counts: dict[str, int] = {}
    for index, line in enumerate(lines, start=1):
        if not line.strip():
            continue
        row = json.loads(line)
        if not isinstance(row, Mapping):
            continue
        label = clean_text(row.get("rule"))
        if selected and label not in selected:
            continue
        mapped_rules = rule_map.get(label, [])
        if args.mapped_only and not mapped_rules:
            continue
        if args.limit_per_rule is not None and counts.get(label, 0) >= args.limit_per_rule:
            continue
        record = record_from_row(
            row,
            index=index,
            source_file=source_file,
            mapped_rules=mapped_rules,
            max_local_edit_chars=args.max_local_edit_chars,
        )
        if record is None:
            continue
        counts[label] = counts.get(label, 0) + 1
        yield record


def main() -> int:
    args = parse_args()
    if args.limit_per_rule is not None and args.limit_per_rule < 1:
        raise ValueError("--limit-per-rule must be >= 1")
    if args.max_local_edit_chars < 1:
        raise ValueError("--max-local-edit-chars must be >= 1")
    count = write_jsonl(iter_records(args), args.output)
    print(f"wrote {count} {DATASET} records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
