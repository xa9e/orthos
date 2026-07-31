#!/usr/bin/env python3
"""Stream clean sentences from an OpenCorpora annotated XML export to JSONL."""

from __future__ import annotations

import argparse
import bz2
import contextlib
import re
import sys
import xml.etree.ElementTree as ET
import zipfile
from collections.abc import Iterator
from typing import BinaryIO
from pathlib import Path

from common import make_record, write_jsonl

DATASET_ID = "opencorpora-clean"
TOKEN_RE = re.compile(r"\S+")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="annot.opcorpora.xml, .bz2, or .zip")
    parser.add_argument("--output", required=True, type=Path, help="Normalized clean-sentence JSONL")
    parser.add_argument("--limit", type=int, help="Stop after N accepted unique sentences")
    parser.add_argument("--min-tokens", type=int, default=2, help="Minimum whitespace token count")
    parser.add_argument("--max-tokens", type=int, default=80, help="Maximum whitespace token count")
    return parser.parse_args()


def local_name(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def sentence_source(sentence: ET.Element) -> str:
    for child in sentence:
        if local_name(child.tag) == "source":
            return "".join(child.itertext())
    return ""


def normalize_sentence(text: str) -> str:
    return re.sub(r"[\r\n\t]+", " ", text).strip()


def zip_xml_member(archive: zipfile.ZipFile) -> str:
    members = sorted(name for name in archive.namelist() if not name.endswith("/") and name.lower().endswith(".xml"))
    if not members:
        raise ValueError("zip archive contains no XML member")
    exact = [name for name in members if Path(name).name == "annot.opcorpora.xml"]
    if len(exact) == 1:
        return exact[0]
    if len(members) != 1:
        raise ValueError(f"zip archive contains multiple XML members: {', '.join(members[:5])}")
    return members[0]


@contextlib.contextmanager
def open_xml(path: Path) -> Iterator[BinaryIO]:
    suffix = path.suffix.casefold()
    if suffix == ".bz2":
        with bz2.open(path, "rb") as stream:
            yield stream
        return
    if suffix == ".zip":
        with zipfile.ZipFile(path) as archive:
            with archive.open(zip_xml_member(archive), "r") as stream:
                yield stream
        return
    with path.open("rb") as stream:
        yield stream


def records_from_xml(
    stream: BinaryIO,
    *,
    source_file: str,
    limit: int | None,
    min_tokens: int,
    max_tokens: int,
) -> Iterator[dict[str, object]]:
    seen: set[str] = set()
    accepted = 0
    ordinal = 0
    for _event, element in ET.iterparse(stream, events=("end",)):
        if local_name(element.tag) != "sentence":
            continue
        ordinal += 1
        text = normalize_sentence(sentence_source(element))
        token_count = len(TOKEN_RE.findall(text))
        sentence_id = element.attrib.get("id") or str(ordinal)
        element.clear()
        if not text or text in seen or not (min_tokens <= token_count <= max_tokens):
            continue
        seen.add(text)
        accepted += 1
        yield make_record(
            record_id=f"{DATASET_ID}/{sentence_id}",
            dataset=DATASET_ID,
            source_file=source_file,
            input_text=text,
            correction=text,
            targets=[text],
            edits=[],
            labels=["clean", "opencorpora"],
            metadata={
                "sentence_id": sentence_id,
                "token_count": token_count,
                "clean_corpus": True,
            },
        )
        if limit is not None and accepted >= limit:
            return


def main() -> int:
    args = parse_args()
    if args.min_tokens < 1:
        raise SystemExit("--min-tokens must be at least 1")
    if args.max_tokens < args.min_tokens:
        raise SystemExit("--max-tokens must be greater than or equal to --min-tokens")
    with open_xml(args.input) as stream:
        count = write_jsonl(
            records_from_xml(
                stream,
                source_file=args.input.name,
                limit=args.limit,
                min_tokens=args.min_tokens,
                max_tokens=args.max_tokens,
            ),
            args.output,
        )
    print(f"wrote {count} clean OpenCorpora sentences to {args.output}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
