#!/usr/bin/env python3
"""Streaming OpenCorpora XML/ZIP/BZ2 converter with linked-lexeme merging.

The OpenCorpora dictionary stores finite verbs, infinitives, participles and
other related forms in separate lexemes connected by ``<link>`` records. This
converter follows the same link inlining direction as the reference pymorphy2
compiler: linked ``to`` lexemes are moved once into the canonical ``from``
lexeme, in source order. A later link to an already moved (therefore empty)
source does not reparent its forms. Link classes that intentionally describe
separate lexical entries are excluded.

Two streaming passes are used. The first keeps only lemma names and the link
graph in memory; the second writes the 5M+ forms directly to project TSV.
"""

from __future__ import annotations

import argparse
import bz2
import contextlib
import csv
import sys
import xml.etree.ElementTree as ET
import zipfile
from collections.abc import Iterator
from pathlib import Path
from typing import BinaryIO

POS_TAGS = {
    "NOUN", "ADJF", "ADJS", "COMP",
    "VERB", "INFN", "PRTF", "PRTS", "GRND",
    "NUMR", "ADVB", "NPRO", "PRED",
    "PREP", "CONJ", "PRCL", "INTJ",
}

GRAMMATICALLY_RELEVANT_POS = {
    "NOUN", "ADJF", "ADJS", "COMP",
    "VERB", "INFN", "PRTF", "PRTS", "GRND",
    "NUMR", "NPRO", "PREP",
}

# Match pymorphy2's OpenCorpora compiler. These link classes describe distinct
# lexical entries and must not share one normal form/paradigm.
EXCLUDED_LINK_TYPES = {"7", "21", "23", "27"}

PROJECT_COLUMNS = (
    "form", "lemma", "pos", "features",
    "lemma_id", "paradigm_id", "source_id", "stress",
)


def local_name(tag: str) -> str:
    return tag.rsplit("}", 1)[-1]


def first_pos(tags: list[str]) -> str:
    for tag in tags:
        if tag in POS_TAGS:
            return tag
    return "Other"


def zip_xml_member(archive: zipfile.ZipFile) -> str:
    members = sorted(
        name
        for name in archive.namelist()
        if not name.endswith("/") and name.casefold().endswith(".xml")
    )
    if not members:
        raise ValueError("zip archive contains no XML member")
    exact = [name for name in members if Path(name).name == "dict.opcorpora.xml"]
    if len(exact) == 1:
        return exact[0]
    if len(members) != 1:
        raise ValueError(
            "zip archive contains multiple XML members: " + ", ".join(members[:5])
        )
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


class LinkPlan:
    def __init__(self, lemma_names: dict[str, str], links: list[tuple[str, str, str]]) -> None:
        self.lemma_names = lemma_names
        self.parents: dict[str, str] = {}
        for link_from, link_to, link_type in links:
            if link_type in EXCLUDED_LINK_TYPES:
                continue
            # OpenCorpora links are ordered move operations. Once a lexeme has
            # been moved, its original bucket is empty; a later link pointing
            # at that same source must not reparent the forms already moved.
            if link_to in self.parents:
                continue
            destination = self.canonical_id(link_from)
            if link_to != destination:
                self.parents[link_to] = destination

    def canonical_id(self, lemma_id: str) -> str:
        path: list[str] = []
        current = lemma_id
        seen: set[str] = set()
        while current in self.parents:
            if current in seen:
                raise ValueError(f"cycle in OpenCorpora links at lemma {current}")
            seen.add(current)
            path.append(current)
            current = self.parents[current]
        for item in path:
            self.parents[item] = current
        return current

    def canonical_lemma(self, lemma_id: str, fallback: str) -> str:
        return self.lemma_names.get(self.canonical_id(lemma_id), fallback)


def direct_child(element: ET.Element, wanted: str) -> ET.Element | None:
    return next(
        (child for child in element if local_name(child.tag) == wanted),
        None,
    )


def grammemes(element: ET.Element) -> list[str]:
    return [
        child.attrib.get("v", "").strip()
        for child in element
        if local_name(child.tag) == "g" and child.attrib.get("v")
    ]


def read_link_plan(path: Path) -> LinkPlan:
    lemma_names: dict[str, str] = {}
    links: list[tuple[str, str, str]] = []

    with open_xml(path) as stream:
        for _event, elem in ET.iterparse(stream, events=("end",)):
            tag = local_name(elem.tag)
            if tag == "lemma":
                lemma_id = elem.attrib.get("id", "")
                lemma_node = direct_child(elem, "l")
                if lemma_id and lemma_node is not None:
                    lemma = lemma_node.attrib.get("t", "").strip()
                    if lemma:
                        lemma_names[lemma_id] = lemma
                elem.clear()
            elif tag == "link":
                link_from = elem.attrib.get("from", "")
                link_to = elem.attrib.get("to", "")
                link_type = elem.attrib.get("type", "")
                if link_from and link_to and link_type:
                    links.append((link_from, link_to, link_type))
                elem.clear()

    return LinkPlan(lemma_names, links)


def stream_opencorpora_xml(
    path: Path,
    source_id: str,
    pos_filter: set[str] | None,
    output: Path,
) -> int:
    plan = read_link_plan(path)
    count = 0

    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("w", encoding="utf-8", newline="") as output_stream:
        writer = csv.writer(output_stream, delimiter="\t", lineterminator="\n")
        writer.writerow(PROJECT_COLUMNS)

        with open_xml(path) as input_stream:
            for _event, elem in ET.iterparse(input_stream, events=("end",)):
                if local_name(elem.tag) != "lemma":
                    if local_name(elem.tag) == "link":
                        elem.clear()
                    continue

                lemma_id = elem.attrib.get("id", "")
                canonical_id = plan.canonical_id(lemma_id) if lemma_id else ""
                lemma_node = direct_child(elem, "l")
                if lemma_node is None:
                    elem.clear()
                    continue
                lemma = lemma_node.attrib.get("t", "").strip()
                canonical_lemma = plan.canonical_lemma(lemma_id, lemma)
                lemma_tags = grammemes(lemma_node)
                seen_in_lexeme: set[tuple[str, str, str, str]] = set()

                for form_node in elem:
                    if local_name(form_node.tag) != "f":
                        continue
                    form = form_node.attrib.get("t", "").strip()
                    if not form or not canonical_lemma:
                        continue
                    all_tags = lemma_tags + grammemes(form_node)
                    pos = first_pos(all_tags)
                    if pos_filter and pos not in pos_filter:
                        continue

                    features = "|".join(value for value in all_tags if value)
                    record_key = (form, canonical_lemma, pos, features)
                    if record_key in seen_in_lexeme:
                        continue
                    seen_in_lexeme.add(record_key)
                    writer.writerow(
                        [
                            form,
                            canonical_lemma,
                            pos,
                            features,
                            f"opencorpora:{canonical_id}" if canonical_id else "",
                            (
                                f"opencorpora:paradigm:{canonical_id}"
                                if canonical_id
                                else ""
                            ),
                            source_id,
                            "",
                        ]
                    )
                    count += 1
                elem.clear()

    return count


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--source-id", default="opencorpora")
    parser.add_argument(
        "--pos-filter",
        action="store_true",
        help="Only include grammatically relevant POS (NOUN, ADJF, VERB, etc.)",
    )
    args = parser.parse_args()

    pos_filter = GRAMMATICALLY_RELEVANT_POS if args.pos_filter else None
    count = stream_opencorpora_xml(args.input, args.source_id, pos_filter, args.output)
    print(f"wrote {count} morphology records to {args.output}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(f"error: {exc}", file=sys.stderr)
        raise SystemExit(1)
