#!/usr/bin/env python3
"""Import a provenance-manifested clean technical prose corpus.

The importer never downloads data and never assumes arbitrary files are clean.
Every source must be explicitly listed in `orthos-technical-corpus.json` with a
license, source URL, and `clean_reference: true` acknowledgement.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any, Iterator, Mapping

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import iter_archive_members, make_record, write_jsonl  # noqa: E402

MANIFEST_NAME = "orthos-technical-corpus.json"
SUPPORTED_SUFFIXES = {".md", ".markdown", ".txt", ".rst"}
CYRILLIC_RE = re.compile(r"[А-Яа-яЁё]")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="Manifested directory or zip archive")
    parser.add_argument("--output", required=True, type=Path, help="Normalized JSONL output")
    parser.add_argument("--manifest", default=MANIFEST_NAME, help="Manifest member name")
    parser.add_argument("--min-chars", type=int, default=20, help="Minimum non-whitespace characters per record")
    parser.add_argument("--include-latin-only", action="store_true", help="Also retain chunks without Cyrillic text")
    return parser.parse_args()


def load_members(input_path: Path) -> dict[str, bytes]:
    return {name: data for name, data in iter_archive_members(input_path)}


def load_manifest(members: Mapping[str, bytes], manifest_name: str) -> dict[str, Any]:
    matches = [name for name in members if name == manifest_name or name.endswith("/" + manifest_name)]
    if len(matches) != 1:
        raise ValueError(f"expected exactly one {manifest_name!r}, found {len(matches)}")
    payload = json.loads(members[matches[0]].decode("utf-8-sig"))
    if not isinstance(payload, dict) or payload.get("schema_version") != 1:
        raise ValueError("technical corpus manifest must be an object with schema_version=1")
    if not str(payload.get("dataset", "")).strip():
        raise ValueError("technical corpus manifest requires non-empty dataset")
    if not isinstance(payload.get("sources"), list) or not payload["sources"]:
        raise ValueError("technical corpus manifest requires non-empty sources list")
    return payload


def validated_source(source: Any, members: Mapping[str, bytes]) -> dict[str, str]:
    if not isinstance(source, dict):
        raise ValueError("every technical corpus source must be an object")
    path = str(source.get("path", "")).strip()
    license_name = str(source.get("license", "")).strip()
    source_url = str(source.get("source_url", "")).strip()
    if not path or path not in members:
        raise ValueError(f"manifest source path is missing from input: {path!r}")
    if Path(path).suffix.lower() not in SUPPORTED_SUFFIXES:
        raise ValueError(f"unsupported technical source type: {path}")
    if not license_name or not source_url:
        raise ValueError(f"manifest source {path!r} requires license and source_url")
    if source.get("clean_reference") is not True:
        raise ValueError(f"manifest source {path!r} must explicitly set clean_reference=true")
    return {"path": path, "license": license_name, "source_url": source_url}


def text_chunks(text: str) -> Iterator[tuple[str, str]]:
    lines = text.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    prose: list[str] = []
    fence: list[str] = []
    fence_marker = ""

    def flush_prose() -> Iterator[tuple[str, str]]:
        nonlocal prose
        if prose:
            value = " ".join(line.strip() for line in prose if line.strip()).strip()
            prose = []
            if value:
                yield "prose", value

    for line in lines:
        stripped = line.lstrip()
        marker = "```" if stripped.startswith("```") else "~~~" if stripped.startswith("~~~") else ""
        if fence_marker:
            fence.append(line)
            if marker == fence_marker:
                yield "code-fence", "\n".join(fence).strip()
                fence = []
                fence_marker = ""
            continue
        if marker:
            yield from flush_prose()
            fence_marker = marker
            fence = [line]
            continue
        if not line.strip():
            yield from flush_prose()
            continue
        prose.append(line)

    yield from flush_prose()
    if fence:
        yield "code-fence", "\n".join(fence).strip()


def iter_records(args: argparse.Namespace) -> Iterator[dict[str, Any]]:
    if args.min_chars < 1:
        raise ValueError("--min-chars must be positive")
    members = load_members(args.input)
    manifest = load_manifest(members, args.manifest)
    dataset = str(manifest["dataset"]).strip()

    for source in manifest["sources"]:
        meta = validated_source(source, members)
        text = members[meta["path"]].decode("utf-8-sig")
        kept = 0
        for chunk_index, (kind, chunk) in enumerate(text_chunks(text), 1):
            compact_len = len(re.sub(r"\s+", "", chunk))
            if compact_len < args.min_chars:
                continue
            if not args.include_latin_only and not CYRILLIC_RE.search(chunk):
                continue
            kept += 1
            labels = ["technical", "clean-reference", f"technical:{kind}"]
            yield make_record(
                record_id=f"{dataset}/{meta['path']}#{chunk_index}",
                dataset=dataset,
                source_file=meta["path"],
                input_text=chunk,
                correction=chunk,
                labels=labels,
                metadata={
                    "expected_rule_ids": [],
                    "license": meta["license"],
                    "source_url": meta["source_url"],
                    "content_kind": kind,
                    "chunk_index": chunk_index,
                },
            )
        if kept == 0:
            raise ValueError(f"manifest source {meta['path']!r} produced no benchmark records")


def main() -> int:
    args = parse_args()
    count = write_jsonl(iter_records(args), args.output)
    print(f"wrote {count} records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
