#!/usr/bin/env python3
"""Create deterministic single-error variants from clean technical benchmark records.

The input must use Orthos' normalized JSONL schema. Only records explicitly marked
as clean references (`clean-reference` label, identical input/correction, and an
empty `metadata.expected_rule_ids`) are eligible. Each generated record contains
exactly one controlled mutation and one expected rule id, so the exact benchmark
can measure recall on real technical prose without manual span annotation.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import Iterator

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "import"))
from common import make_record, read_jsonl, write_jsonl  # noqa: E402

from technical_error_mutations import MUTATIONS  # noqa: E402


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="Clean normalized technical JSONL")
    parser.add_argument("--output", required=True, type=Path, help="Generated dirty JSONL")
    parser.add_argument(
        "--max-variants-per-record",
        type=int,
        default=4,
        help="Maximum single-error variants emitted for each clean record (default: 4).",
    )
    return parser.parse_args()


def is_explicit_clean_reference(record: dict) -> bool:
    metadata = record.get("metadata")
    return (
        "clean-reference" in record.get("labels", [])
        and record.get("input") == record.get("correction")
        and isinstance(metadata, dict)
        and metadata.get("expected_rule_ids") == []
    )


def generated_records(args: argparse.Namespace) -> Iterator[dict]:
    if args.max_variants_per_record < 1:
        raise ValueError("--max-variants-per-record must be positive")
    for record in read_jsonl(args.input):
        if not is_explicit_clean_reference(record):
            continue
        target = record["input"]
        emitted = 0
        for mutation in MUTATIONS:
            source = mutation.apply(target)
            if source is None:
                continue
            metadata = dict(record.get("metadata") or {})
            metadata.update(
                {
                    "expected_rule_ids": [mutation.rule_id],
                    "expected_auto_fix": True,
                    "injected_error": mutation.name,
                    "injected_from_record_id": record["id"],
                }
            )
            labels = [label for label in record.get("labels", []) if label != "clean-reference"]
            labels.extend(["technical-error", f"injected:{mutation.name}"])
            yield make_record(
                record_id=f"{record['id']}@{mutation.name}",
                dataset=f"{record['dataset']}-injected",
                source_file=record["source_file"],
                input_text=source,
                correction=target,
                labels=labels,
                metadata=metadata,
            )
            emitted += 1
            if emitted >= args.max_variants_per_record:
                break


def main() -> int:
    args = parse_args()
    count = write_jsonl(generated_records(args), args.output)
    if count == 0:
        raise ValueError("no applicable mutations were found in explicit clean-reference records")
    print(f"wrote {count} injected records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
