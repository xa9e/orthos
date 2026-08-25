#!/usr/bin/env python3
"""Import RuBLiMP minimal pairs as paired Orthos diagnostic examples."""

from __future__ import annotations

import argparse
import csv
import io
import json
import re
import sys
from pathlib import Path
from typing import Any, Iterable, Mapping

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import clean_text, iter_archive_members, make_record, unique_preserve_order, write_jsonl  # noqa: E402
from pair_alignment import exact_fragment_replacement_span, single_contiguous_edit_span  # noqa: E402

DATASET = "rublimp"
ROOT = Path(__file__).resolve().parents[2]
UNOBSERVABLE_GENDER_PRONOUNS = {"я", "ты"}
CLAUSE_BOUNDARY_RE = re.compile(r"[.!?;:,—–\n]")
WORD_RE = re.compile(r"[А-Яа-яЁёA-Za-z-]+")
SUBORDINATOR_WORDS = {"что", "чтобы", "как", "когда", "если", "пока", "который", "которая", "которое", "которые"}
DEFAULT_RULE_MAP = ROOT / "data/eval/mappings/rublimp-to-orthos.json"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="RuBLiMP repository/archive/directory")
    parser.add_argument("--output", required=True, type=Path, help="Output normalized JSONL")
    parser.add_argument("--rule-map", type=Path, default=DEFAULT_RULE_MAP)
    parser.add_argument("--subtype", action="append", default=[], help="Keep only this subtype; repeatable")
    parser.add_argument("--level", action="append", default=[], help="Keep only this RuBLiMP level; repeatable")
    parser.add_argument("--mapped-only", action="store_true", help="Keep only subtypes mapped to Orthos rules")
    parser.add_argument("--limit-per-subtype", type=int, help="Optional deterministic row limit per subtype")
    return parser.parse_args()


def load_rule_map(path: Path) -> dict[str, list[str]]:
    payload = json.loads(path.read_text(encoding="utf-8"))
    raw = payload.get("mappings", {})
    if not isinstance(raw, Mapping):
        raise ValueError(f"{path}: mappings must be an object")
    result: dict[str, list[str]] = {}
    for subtype, values in raw.items():
        if not isinstance(subtype, str) or not isinstance(values, list) or any(not isinstance(value, str) for value in values):
            raise ValueError(f"{path}: invalid mapping for {subtype!r}")
        result[subtype] = unique_preserve_order(values)
    return result


def dataset_csv_members(input_path: Path) -> Iterable[tuple[str, bytes]]:
    for name, data in iter_archive_members(input_path):
        path = Path(name)
        if path.suffix.casefold() == ".csv" and len(path.parts) >= 2 and path.parts[-2] == "datasets":
            yield name, data


def aligned_pair(row: Mapping[str, str]) -> tuple[Any, str]:
    corrupted = row.get("target_sentence", "")
    clean = row.get("source_sentence", "")
    bad_word = row.get("target_word", "")
    good_word = row.get("source_word", "")
    aligned = exact_fragment_replacement_span(corrupted, bad_word, clean, good_word)
    if aligned is not None:
        return aligned, "exact_word_replacement"
    fallback = single_contiguous_edit_span(corrupted, clean)
    if fallback is not None and local_fallback_alignment(row, fallback):
        return fallback, "minimal_contiguous_diff"
    if fallback is not None:
        return None, "nonlocal_diff"
    return None, "unaligned"


def local_fallback_alignment(row: Mapping[str, str], alignment: Any) -> bool:
    bad_word = row.get("target_word", "").replace("­", "")
    good_word = row.get("source_word", "").replace("­", "")
    bad_diff = alignment.corrupted_fragment
    good_diff = alignment.replacement
    if any(char.isspace() for char in bad_diff) or any(char.isspace() for char in good_diff):
        return False
    allowance = max(len(bad_word), len(good_word), 1) + 2
    return len(bad_diff) <= allowance and len(good_diff) <= allowance


def effective_rule_mapping(
    row: Mapping[str, str],
    subtype: str,
    mapped_rules: list[str],
    alignment_kind: str,
) -> tuple[list[str], str]:
    if (
        subtype == "noun_subj_predicate_agreement_gender"
        and "ru.grammar.subject_predicate_agreement_basic" in mapped_rules
        and alignment_kind == "exact_word_replacement"
        and local_first_second_person_gender_is_unobservable(row)
    ):
        return [], "first_or_second_person_gender_not_observable_from_sentence"
    return mapped_rules, ""


def local_first_second_person_gender_is_unobservable(row: Mapping[str, str]) -> bool:
    sentence = row.get("target_sentence", "")
    target = row.get("target_word", "")
    if not sentence or not target:
        return False
    matches = list(
        re.finditer(
            rf"(?<![А-Яа-яЁёA-Za-z-]){re.escape(target)}(?![А-Яа-яЁёA-Za-z-])",
            sentence,
            flags=re.IGNORECASE,
        )
    )
    if len(matches) != 1:
        return False
    target_match = matches[0]
    left_boundary = 0
    for boundary in CLAUSE_BOUNDARY_RE.finditer(sentence, 0, target_match.start()):
        left_boundary = boundary.end()
    right_match = CLAUSE_BOUNDARY_RE.search(sentence, target_match.end())
    right_boundary = right_match.start() if right_match else len(sentence)
    segment = sentence[left_boundary:right_boundary]
    target_local = target_match.start() - left_boundary
    words = list(WORD_RE.finditer(segment))
    target_word_index = next(
        (index for index, word in enumerate(words) if word.start() <= target_local < word.end()),
        None,
    )
    if target_word_index is None:
        return False
    for index, word in enumerate(words):
        if word.group(0).casefold() not in UNOBSERVABLE_GENDER_PRONOUNS:
            continue
        if abs(index - target_word_index) > 5:
            continue
        lo, hi = sorted((index, target_word_index))
        between = {item.group(0).casefold() for item in words[lo + 1 : hi]}
        if not (between & SUBORDINATOR_WORDS):
            return True
    return False


def row_record(
    row: Mapping[str, str],
    *,
    source_file: str,
    row_index: int,
    subtype: str,
    mapped_rules: list[str],
) -> dict[str, Any] | None:
    clean = row.get("source_sentence", "")
    corrupted = row.get("target_sentence", "")
    if not clean.strip() or not corrupted.strip() or clean == corrupted:
        return None
    alignment, alignment_kind = aligned_pair(row)
    mapped_rules, mapping_suppression = effective_rule_mapping(
        row, subtype, mapped_rules, alignment_kind
    )
    expected_issues: list[dict[str, Any]] = []
    edits: list[dict[str, Any]] = []
    if alignment is not None:
        replacement = (
            alignment.replacement if alignment_kind == "exact_word_replacement" else ""
        )
        issue: dict[str, Any] = {
            "start": alignment.start,
            "end": alignment.end,
            "external_label": subtype,
            "generator": "rublimp",
        }
        if mapped_rules:
            issue["rule_ids_any_of"] = mapped_rules
        if replacement:
            issue["replacement_any_of"] = [replacement]
        expected_issues.append(issue)
        edits.append(
            {
                "start": alignment.start,
                "end": alignment.end,
                "source_word": row.get("source_word", ""),
                "target_word": row.get("target_word", ""),
                "replacement": replacement,
                "alignment": alignment_kind,
            }
        )
    identifier = clean_text(row.get("id")) or str(row_index)
    labels = unique_preserve_order(
        [row.get("level"), row.get("phenomenon"), row.get("PID"), subtype]
    )
    return make_record(
        record_id=f"{DATASET}/{subtype}-{identifier}",
        dataset=DATASET,
        source_file=source_file,
        input_text=corrupted,
        correction=clean,
        targets=[clean],
        edits=edits,
        labels=labels,
        metadata={
            "level": clean_text(row.get("level")),
            "phenomenon": clean_text(row.get("phenomenon")),
            "PID": clean_text(row.get("PID")),
            "subtype": subtype,
            "domain": clean_text(row.get("domain")),
            "tree_depth": clean_text(row.get("tree_depth")),
            "source_word": row.get("source_word", ""),
            "target_word": row.get("target_word", ""),
            "pair_orientation": "input=RuBLiMP target_sentence (ungrammatical); correction=source_sentence (grammatical)",
            "paired_differential": True,
            "span_alignment": alignment_kind,
            "span_unit": "utf8_bytes",
            "orthos_rule_mapping": mapped_rules,
            "orthos_mapping_suppression": mapping_suppression,
            "expected_issues": expected_issues,
        },
    )


def iter_records(args: argparse.Namespace) -> Iterable[dict[str, Any]]:
    rule_map = load_rule_map(args.rule_map)
    selected_subtypes = set(args.subtype)
    selected_levels = {value.casefold() for value in args.level}
    for source_file, data in dataset_csv_members(args.input):
        subtype_from_file = Path(source_file).stem
        if selected_subtypes and subtype_from_file not in selected_subtypes:
            continue
        reader = csv.DictReader(io.StringIO(data.decode("utf-8-sig")))
        emitted = 0
        for row_index, row in enumerate(reader, start=2):
            subtype = clean_text(row.get("subtype")) or subtype_from_file
            level = clean_text(row.get("level"))
            if selected_subtypes and subtype not in selected_subtypes:
                continue
            if selected_levels and level.casefold() not in selected_levels:
                continue
            mapped_rules = rule_map.get(subtype, rule_map.get(subtype_from_file, []))
            if args.mapped_only and not mapped_rules:
                continue
            record = row_record(
                row,
                source_file=source_file,
                row_index=row_index,
                subtype=subtype,
                mapped_rules=mapped_rules,
            )
            if record is None:
                continue
            if args.mapped_only and not record["metadata"]["orthos_rule_mapping"]:
                continue
            yield record
            emitted += 1
            if args.limit_per_subtype is not None and emitted >= args.limit_per_subtype:
                break


def main() -> int:
    args = parse_args()
    if args.limit_per_subtype is not None and args.limit_per_subtype < 1:
        raise ValueError("--limit-per-subtype must be >= 1")
    count = write_jsonl(iter_records(args), args.output)
    print(f"wrote {count} {DATASET} records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
