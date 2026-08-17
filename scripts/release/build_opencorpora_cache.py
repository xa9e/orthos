#!/usr/bin/env python3
"""Build a native linked-lexeme RLM2 cache from an OpenCorpora dictionary."""

from __future__ import annotations

import argparse
import bz2
import contextlib
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile
from collections.abc import Iterator
from pathlib import Path
from typing import BinaryIO

ROOT = Path(__file__).resolve().parents[2]
CONVERTER = ROOT / "scripts/import_morph/convert_opencorpora_streaming.py"
COMPILER_SUMMARY_RE = re.compile(
    r"Wrote (?P<analyses>\d+) analyses in (?P<form_groups>\d+) form groups"
)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", required=True, type=Path, help="dict.opcorpora.xml, .bz2 or .zip")
    parser.add_argument("--work-dir", required=True, type=Path)
    parser.add_argument("--output-cache", required=True, type=Path)
    parser.add_argument("--orthos-bin", type=Path, default=ROOT / "target/release/orthos")
    parser.add_argument("--source-id", default="opencorpora")
    parser.add_argument("--sort-memory", default="1G")
    parser.add_argument("--sort-parallel", type=int, default=max(1, min(4, os.cpu_count() or 1)))
    parser.add_argument("--keep-tsv", action="store_true")
    return parser.parse_args()


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        while chunk := stream.read(8 * 1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def zip_xml_member(archive: zipfile.ZipFile) -> str:
    members = sorted(
        name
        for name in archive.namelist()
        if not name.endswith("/") and name.casefold().endswith(".xml")
    )
    exact = [name for name in members if Path(name).name == "dict.opcorpora.xml"]
    if len(exact) == 1:
        return exact[0]
    if len(members) != 1:
        raise ValueError("dictionary archive must contain exactly one identifiable XML member")
    return members[0]


@contextlib.contextmanager
def open_xml(path: Path) -> Iterator[BinaryIO]:
    if path.suffix.casefold() == ".zip":
        with zipfile.ZipFile(path) as archive:
            with archive.open(zip_xml_member(archive), "r") as stream:
                yield stream
        return
    if path.suffix.casefold() == ".bz2":
        with bz2.open(path, "rb") as stream:
            yield stream
        return
    with path.open("rb") as stream:
        yield stream


def dictionary_metadata(path: Path) -> dict[str, object]:
    attributes: dict[str, str] = {}
    with open_xml(path) as stream:
        for _event, element in ET.iterparse(stream, events=("start",)):
            if element.tag.rsplit("}", 1)[-1] == "dictionary":
                attributes = dict(element.attrib)
                break
    return {
        "file": path.name,
        "bytes": path.stat().st_size,
        "sha256": sha256(path),
        "version": attributes.get("version"),
        "revision": attributes.get("revision"),
    }


def run_checked(command: list[str], *, cwd: Path = ROOT) -> subprocess.CompletedProcess[str]:
    print("+", " ".join(command), file=sys.stderr)
    completed = subprocess.run(command, cwd=cwd, text=True, capture_output=True, check=True)
    if completed.stdout:
        print(completed.stdout, end="", file=sys.stderr)
    if completed.stderr:
        print(completed.stderr, end="", file=sys.stderr)
    return completed


def compile_cache_command(
    orthos_bin: Path, sorted_tsv: Path, output_cache: Path
) -> list[str]:
    return [
        str(orthos_bin),
        "compile-lexicon",
        "--input",
        str(sorted_tsv),
        "--output",
        str(output_cache),
        "--sorted-tsv",
        "--with-indexes",
    ]


def verify_cache_command(orthos_bin: Path, output_cache: Path) -> list[str]:
    return [
        str(orthos_bin),
        "morph-status",
        "--morph-lexicon",
        str(output_cache),
        "--require-production",
        "--require-indexes",
    ]


def cache_component_metadata(path: Path, expected_magic: bytes) -> dict[str, object]:
    if not path.is_file():
        raise SystemExit(f"missing compiled cache component: {path}")
    with path.open("rb") as stream:
        magic = stream.read(4)
    if magic != expected_magic:
        raise SystemExit(
            f"unexpected compiled cache component magic in {path}: {magic!r}; "
            f"expected {expected_magic!r}"
        )
    return {
        "file": path.name,
        "magic": magic.decode("ascii"),
        "bytes": path.stat().st_size,
        "sha256": sha256(path),
    }


def sort_tsv(source: Path, destination: Path, work_dir: Path, memory: str, parallel: int) -> None:
    if shutil.which("sort") is None:
        raise SystemExit("GNU sort is required")
    temp = destination.with_suffix(destination.suffix + ".tmp")
    temp.unlink(missing_ok=True)
    with source.open("rb") as input_stream, temp.open("wb") as output_stream:
        header = input_stream.readline()
        if not header.startswith(b"form\tlemma\tpos\tfeatures"):
            raise ValueError("unexpected project TSV header")
        output_stream.write(header)
        environment = dict(os.environ)
        environment["LC_ALL"] = "C"
        process = subprocess.Popen(
            [
                "sort",
                "-u",
                f"--parallel={parallel}",
                "-S",
                memory,
                "-T",
                str(work_dir),
            ],
            stdin=subprocess.PIPE,
            stdout=output_stream,
            stderr=subprocess.PIPE,
            env=environment,
        )
        assert process.stdin is not None
        shutil.copyfileobj(input_stream, process.stdin, length=8 * 1024 * 1024)
        process.stdin.close()
        stderr = process.stderr.read().decode("utf-8", errors="replace") if process.stderr else ""
        return_code = process.wait()
        if return_code != 0:
            raise subprocess.CalledProcessError(return_code, process.args, stderr=stderr)
    temp.replace(destination)


def main() -> int:
    args = parse_args()
    args.work_dir.mkdir(parents=True, exist_ok=True)
    args.output_cache.parent.mkdir(parents=True, exist_ok=True)
    if not args.orthos_bin.is_file():
        raise SystemExit(f"orthos binary does not exist: {args.orthos_bin}")

    linked_tsv = args.work_dir / "opencorpora-linked.tsv"
    sorted_tsv = args.work_dir / "opencorpora-linked.sorted.tsv"
    run_checked(
        [
            sys.executable,
            str(CONVERTER),
            "--input",
            str(args.input),
            "--output",
            str(linked_tsv),
            "--source-id",
            args.source_id,
        ]
    )
    print(f"Sorting {linked_tsv} -> {sorted_tsv}", file=sys.stderr)
    sort_tsv(linked_tsv, sorted_tsv, args.work_dir, args.sort_memory, args.sort_parallel)
    compiled = run_checked(
        compile_cache_command(args.orthos_bin, sorted_tsv, args.output_cache)
    )
    run_checked(verify_cache_command(args.orthos_bin, args.output_cache))
    summary = COMPILER_SUMMARY_RE.search(compiled.stderr)
    cache_meta = cache_component_metadata(args.output_cache, b"RLM2")
    form_index_meta = cache_component_metadata(
        Path(f"{args.output_cache}.idx"), b"RLI3"
    )
    lemma_index_meta = cache_component_metadata(
        Path(f"{args.output_cache}.lidx"), b"RLL1"
    )

    build_info = {
        "schema": "orthos.opencorpora-cache-build.v1",
        "source_dictionary": dictionary_metadata(args.input),
        "linked_lexemes": True,
        "link_semantics": "ordered_move_once",
        "excluded_link_types": ["7", "21", "23", "27"],
        "cache": {
            **cache_meta,
            "analyses": int(summary.group("analyses")) if summary else None,
            "form_groups": int(summary.group("form_groups")) if summary else None,
        },
        "form_index": form_index_meta,
        "lemma_index": lemma_index_meta,
    }
    info_path = Path(f"{args.output_cache}.build.json")
    info_path.write_text(json.dumps(build_info, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(build_info, ensure_ascii=False, indent=2))

    if not args.keep_tsv:
        linked_tsv.unlink(missing_ok=True)
        sorted_tsv.unlink(missing_ok=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
