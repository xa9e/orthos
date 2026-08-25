#!/usr/bin/env python3
"""Import GERA M2 splits into Orthos diagnostic JSONL with UTF-8-byte gold spans."""

from __future__ import annotations

import argparse
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any, Iterable

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import clean_text, find_member, make_record, unique_preserve_order, write_jsonl  # noqa: E402
from m2_common import (  # noqa: E402
    apply_token_edits,
    correction_surface,
    detokenize_tokens,
    m2_token_span_to_bytes,
)

DATASET = "gera"
SPLITS = ("train", "dev", "test")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="GERA repository/archive/directory")
    parser.add_argument("--output", required=True, type=Path, help="Output normalized JSONL")
    parser.add_argument("--split", choices=(*SPLITS, "all"), default="all")
    parser.add_argument(
        "--drop-clean",
        action="store_true",
        help="Drop noop-only sentences. Default keeps them as exact clean controls.",
    )
    return parser.parse_args()


def parse_annotation(line: str, *, block_index: int, edit_index: int) -> dict[str, Any] | None:
    if not line.startswith("A "):
        return None
    parts = line[2:].split("|||")
    if len(parts) < 3:
        return None
    span = parts[0].split()
    if len(span) != 2:
        return None
    try:
        token_start, token_end = (int(span[0]), int(span[1]))
    except ValueError:
        return None
    return {
        "id": f"block-{block_index}-edit-{edit_index}",
        "token_start": token_start,
        "token_end": token_end,
        "tag": clean_text(parts[1]),
        "correction": parts[2],
        "requirement": clean_text(parts[3]) if len(parts) > 3 else "",
        "remarks": clean_text(parts[4]) if len(parts) > 4 else "",
        "annotator": clean_text(parts[5]) if len(parts) > 5 else "0",
    }


def is_noop(edit: dict[str, Any]) -> bool:
    return edit["token_start"] < 0 or edit["token_end"] < 0 or clean_text(edit["tag"]).casefold() == "noop"


def expected_issue(edit: dict[str, Any], detokenized: Any) -> dict[str, Any]:
    start, end = m2_token_span_to_bytes(detokenized, edit["token_start"], edit["token_end"])
    replacement = correction_surface(edit.get("correction"))
    issue: dict[str, Any] = {
        "start": start,
        "end": end,
        "external_label": clean_text(edit.get("tag")),
        "source": "GERA/M2",
    }
    issue["replacement_any_of"] = [replacement]
    return issue


def records_from_m2(data: bytes, source_file: str, split: str, *, drop_clean: bool) -> Iterable[dict[str, Any]]:
    text = data.decode("utf-8-sig", errors="replace")
    blocks = [block for block in text.split("\n\n") if block.strip()]
    for block_index, block in enumerate(blocks, start=1):
        lines = [line for line in block.splitlines() if line.strip()]
        if not lines or not lines[0].startswith("S "):
            continue
        tokens = lines[0][2:].strip().split()
        detokenized = detokenize_tokens(tokens)
        annotations = [
            parsed
            for edit_index, line in enumerate(lines[1:], start=1)
            if (parsed := parse_annotation(line, block_index=block_index, edit_index=edit_index)) is not None
        ]
        by_annotator: dict[str, list[dict[str, Any]]] = defaultdict(list)
        for annotation in annotations:
            by_annotator[annotation["annotator"]].append(annotation)
        annotators = sorted(by_annotator) or ["0"]
        primary_annotator = annotators[0]
        primary_edits = [edit for edit in by_annotator.get(primary_annotator, []) if not is_noop(edit)]
        if drop_clean and not primary_edits:
            continue

        targets = []
        for annotator in annotators:
            edits = [edit for edit in by_annotator.get(annotator, []) if not is_noop(edit)]
            targets.append(apply_token_edits(tokens, edits) if edits else detokenized.text)
        correction = targets[0] if targets else detokenized.text

        normalized_edits = []
        for edit in primary_edits:
            start, end = m2_token_span_to_bytes(detokenized, edit["token_start"], edit["token_end"])
            normalized_edits.append({**edit, "start": start, "end": end, "source_file": source_file})
        expectations = [expected_issue(edit, detokenized) for edit in primary_edits]
        labels = unique_preserve_order(edit.get("tag") for edit in primary_edits)
        yield make_record(
            record_id=f"{DATASET}/{split}-{block_index}",
            dataset=DATASET,
            source_file=source_file,
            input_text=detokenized.text,
            correction=correction,
            targets=targets,
            edits=normalized_edits,
            labels=labels,
            metadata={
                "split": split,
                "m2_block_index": block_index,
                "annotators": annotators,
                "primary_annotator": primary_annotator,
                "expected_issues": expectations,
                "clean_control": not primary_edits,
                "span_unit": "utf8_bytes",
            },
        )


def iter_records(input_path: Path, split: str, *, drop_clean: bool) -> Iterable[dict[str, Any]]:
    selected = SPLITS if split == "all" else (split,)
    for selected_split in selected:
        suffix = f"GERA.{selected_split}.m2"
        source_file, data = find_member(input_path, suffix)
        yield from records_from_m2(data, source_file, selected_split, drop_clean=drop_clean)


def main() -> int:
    args = parse_args()
    count = write_jsonl(iter_records(args.input, args.split, drop_clean=args.drop_clean), args.output)
    print(f"wrote {count} {DATASET} records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
