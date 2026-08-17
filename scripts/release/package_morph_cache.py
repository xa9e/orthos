#!/usr/bin/env python3
"""Package a current-format orthos morphology cache for a GitHub release."""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import shutil
import struct
import subprocess
from pathlib import Path

EXPECTED = (
    ("cache", "", b"RLM2", "opencorpora.rlm2.bincache.zst", "opencorpora.bincache"),
    ("form_index", ".idx", b"RLI3", "opencorpora.rli3.idx.zst", "opencorpora.bincache.idx"),
    ("lemma_index", ".lidx", b"RLL1", "opencorpora.rll1.lidx.zst", "opencorpora.bincache.lidx"),
)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", required=True, type=Path, help="Current RLM2 .bincache")
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--release-tag", default="morph-cache-v2")
    parser.add_argument("--compression-level", type=int, default=19)
    parser.add_argument("--build-info", type=Path, help="JSON emitted by build_opencorpora_cache.py")
    return parser.parse_args()


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        while chunk := stream.read(8 * 1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def verify_magic(path: Path, expected: bytes) -> str:
    if not path.is_file():
        raise SystemExit(f"missing cache component: {path}")
    with path.open("rb") as stream:
        actual = stream.read(4)
    if actual != expected:
        raise SystemExit(
            f"unexpected magic in {path}: expected {expected!r}, found {actual!r}"
        )
    return actual.decode("ascii")


def cache_stamp(path: Path) -> tuple[int, int, int]:
    stat = path.stat()
    return (
        stat.st_size,
        stat.st_mtime_ns // 1_000_000_000,
        stat.st_mtime_ns % 1_000_000_000,
    )


def read_index_stamp(path: Path, expected_magic: bytes) -> tuple[int, int, int, int]:
    if not path.is_file():
        raise SystemExit(f"missing cache component: {path}")
    with path.open("rb") as handle:
        header = handle.read(28)
    if len(header) != 28:
        raise SystemExit(f"truncated index header: {path}")
    magic, cache_bytes, modified_secs, modified_nanos, bucket_count = struct.unpack(
        "<4sQQII", header
    )
    if magic != expected_magic:
        raise SystemExit(
            f"unexpected magic in {path}: expected {expected_magic!r}, found {magic!r}"
        )
    return cache_bytes, modified_secs, modified_nanos, bucket_count


def verify_index_identity(cache: Path) -> tuple[int, int, int]:
    expected = cache_stamp(cache)
    for suffix, magic in ((".idx", b"RLI3"), (".lidx", b"RLL1")):
        path = Path(f"{cache}{suffix}")
        cache_bytes, modified_secs, modified_nanos, bucket_count = read_index_stamp(
            path, magic
        )
        actual = (cache_bytes, modified_secs, modified_nanos)
        if actual != expected:
            raise SystemExit(
                f"index {path} describes cache stamp {actual}, expected {expected}"
            )
        if bucket_count != 65_536:
            raise SystemExit(
                f"index {path} has {bucket_count} buckets, expected 65536"
            )
    return expected


def compress(source: Path, destination: Path, level: int) -> None:
    subprocess.run(
        [
            "zstd",
            "-T0",
            f"-{level}",
            "--force",
            "--no-progress",
            str(source),
            "-o",
            str(destination),
        ],
        check=True,
    )


def main() -> int:
    args = parse_args()
    if shutil.which("zstd") is None:
        raise SystemExit("zstd executable is required")
    args.output_dir.mkdir(parents=True, exist_ok=True)
    source_stamp = verify_index_identity(args.cache)

    assets: list[dict[str, object]] = []
    checksum_lines: list[str] = []
    for component, suffix, expected_magic, asset_name, install_name in EXPECTED:
        source = Path(f"{args.cache}{suffix}")
        magic = verify_magic(source, expected_magic)
        destination = args.output_dir / asset_name
        compress(source, destination, args.compression_level)
        asset_hash = sha256(destination)
        checksum_lines.append(f"{asset_hash}  {asset_name}")
        assets.append(
            {
                "component": component,
                "magic": magic,
                "asset": asset_name,
                "install_as": install_name,
                "uncompressed_bytes": source.stat().st_size,
                "compressed_bytes": destination.stat().st_size,
                "sha256_uncompressed": sha256(source),
                "sha256_asset": asset_hash,
            }
        )

    generated_at = dt.datetime.now(dt.UTC).replace(microsecond=0).isoformat()
    manifest = {
        "schema": "orthos.morph-cache.release.v1",
        "release_tag": args.release_tag,
        "generated_at": generated_at,
        "cache_format": "RLM2/RLI3/RLL1",
        "cache_source_stamp": {
            "bytes": source_stamp[0],
            "modified_secs": source_stamp[1],
            "modified_nanos": source_stamp[2],
        },
        "license": "OpenCorpora CC BY-SA 3.0",
        "assets": assets,
    }
    if args.build_info:
        manifest["build"] = json.loads(args.build_info.read_text(encoding="utf-8"))
    manifest_path = args.output_dir / "opencorpora-morph-cache-v2.manifest.json"
    manifest_path.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    checksum_lines.append(f"{sha256(manifest_path)}  {manifest_path.name}")
    (args.output_dir / "SHA256SUMS").write_text(
        "\n".join(checksum_lines) + "\n", encoding="utf-8"
    )

    notes = f"""# OpenCorpora morphology cache v2

Current native orthos morphology format: `RLM2` cache, `RLI3` form index,
and `RLL1` lemma index. This release is built directly from OpenCorpora XML
with linked lexemes applied as ordered one-time moves, so finite verbs,
infinitives and related forms use one canonical lemma/paradigm without
reparenting an already moved shared form. Source revision and SHA-256 are
embedded in the manifest. The legacy `morph-cache-v1` (`RLM1`/`RLI2`) release is deprecated and
should not be used for new installations.

Install all three assets as:

- `opencorpora.rlm2.bincache.zst` → `data/lexicon/opencorpora.bincache`
- `opencorpora.rli3.idx.zst` → `data/lexicon/opencorpora.bincache.idx`
- `opencorpora.rll1.lidx.zst` → `data/lexicon/opencorpora.bincache.lidx`

Verify downloads with `SHA256SUMS`. RLI3/RLL1 bind to the RLM2 source stamp;
the installer restores that stamp after decompression before activating the set.
Dictionary data is derived from OpenCorpora and distributed under CC BY-SA 3.0. Release tag: `{args.release_tag}`.
"""
    (args.output_dir / "RELEASE_NOTES.md").write_text(notes, encoding="utf-8")
    print(json.dumps(manifest, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
