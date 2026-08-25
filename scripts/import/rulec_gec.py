#!/usr/bin/env python3
"""Import locally obtained RULEC-GEC M2 splits into Orthos diagnostic JSONL."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import Any, Iterable

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import clean_text, find_member, make_record, unique_preserve_order, write_jsonl  # noqa: E402
from m2_common import apply_token_edits, correction_surface, detokenize_tokens, m2_token_span_to_bytes  # noqa: E402

DATASET = "rulec-gec"
SPLITS = ("train", "dev", "test")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="Locally obtained RULEC-GEC directory/archive")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--split", choices=(*SPLITS, "all"), default="all")
    parser.add_argument("--drop-clean", action="store_true", help="Drop M2 blocks with no edits")
    return parser.parse_args()


def parse_edit(line: str, *, block_index: int, edit_index: int) -> dict[str, Any] | None:
    if not line.startswith("A "):
        return None
    parts = line[2:].split("|||")
    if len(parts) < 3:
        return None
    span = parts[0].split()
    if len(span) != 2:
        return None
    try:
        token_start, token_end = int(span[0]), int(span[1])
    except ValueError:
        return None
    if token_start < 0 or token_end < 0 or clean_text(parts[1]).casefold() == "noop":
        return None
    return {
        "id": f"block-{block_index}-edit-{edit_index}",
        "token_start": token_start,
        "token_end": token_end,
        "tag": clean_text(parts[1]),
        "correction": parts[2],
        "required": clean_text(parts[4]) if len(parts) > 4 else "",
        "annotator": clean_text(parts[-1]) if parts else "0",
    }


def records_from_m2(data: bytes, source_file: str, split: str, *, drop_clean: bool) -> Iterable[dict[str, Any]]:
    text = data.decode("utf-8-sig", errors="replace")
    blocks = [block for block in text.split("\n\n") if block.strip()]
    for block_index, block in enumerate(blocks, start=1):
        lines = [line for line in block.splitlines() if line.strip()]
        if not lines or not lines[0].startswith("S "):
            continue
        tokens = lines[0][2:].strip().split()
        detokenized = detokenize_tokens(tokens)
        edits = [
            edit
            for edit_index, line in enumerate(lines[1:], start=1)
            if (edit := parse_edit(line, block_index=block_index, edit_index=edit_index)) is not None
        ]
        if drop_clean and not edits:
            continue
        correction = apply_token_edits(tokens, edits) if edits else detokenized.text
        normalized_edits = []
        expected_issues = []
        for edit in edits:
            start, end = m2_token_span_to_bytes(detokenized, edit["token_start"], edit["token_end"])
            replacement = correction_surface(edit.get("correction"))
            normalized_edits.append({**edit, "start": start, "end": end, "source_file": source_file})
            issue: dict[str, Any] = {
                "start": start,
                "end": end,
                "external_label": edit["tag"],
                "source": "RULEC-GEC/M2",
            }
            if replacement:
                issue["replacement_any_of"] = [replacement]
            expected_issues.append(issue)
        yield make_record(
            record_id=f"{DATASET}/{split}-{block_index}",
            dataset=DATASET,
            source_file=source_file,
            input_text=detokenized.text,
            correction=correction,
            targets=[correction],
            edits=normalized_edits,
            labels=unique_preserve_order(edit["tag"] for edit in edits),
            metadata={
                "split": split,
                "m2_block_index": block_index,
                "expected_issues": expected_issues,
                "clean_control": not edits,
                "span_unit": "utf8_bytes",
                "access_note": "RULEC-GEC must be obtained under the upstream User Agreement before import.",
            },
        )


def iter_records(input_path: Path, split: str, *, drop_clean: bool) -> Iterable[dict[str, Any]]:
    selected = SPLITS if split == "all" else (split,)
    for selected_split in selected:
        suffix = f"RULEC-GEC.{selected_split}.M2"
        source_file, data = find_member(input_path, suffix)
        yield from records_from_m2(data, source_file, selected_split, drop_clean=drop_clean)


def main() -> int:
    args = parse_args()
    count = write_jsonl(iter_records(args.input, args.split, drop_clean=args.drop_clean), args.output)
    print(f"wrote {count} {DATASET} records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
