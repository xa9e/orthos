from __future__ import annotations

import importlib.util
import os
import struct
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/release/package_morph_cache.py"
SPEC = importlib.util.spec_from_file_location("package_morph_cache", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def _write_fixture(tmp_path: Path, *, lemma_size_delta: int = 0) -> Path:
    cache = tmp_path / "opencorpora.bincache"
    cache.write_bytes(b"RLM2-fixture-cache\n")
    secs = 1_725_000_000
    nanos = 222_333_444
    stamp_ns = secs * 1_000_000_000 + nanos
    os.utime(cache, ns=(stamp_ns, stamp_ns))

    def index(path: Path, magic: bytes, size_delta: int = 0) -> None:
        header = struct.pack(
            "<4sQQII",
            magic,
            cache.stat().st_size + size_delta,
            secs,
            nanos,
            65_536,
        )
        path.write_bytes(header + b"body")

    index(Path(f"{cache}.idx"), b"RLI3")
    index(Path(f"{cache}.lidx"), b"RLL1", lemma_size_delta)
    return cache


def test_verify_index_identity_accepts_matching_cache_and_sidecars(tmp_path: Path) -> None:
    cache = _write_fixture(tmp_path)
    assert MODULE.verify_index_identity(cache) == (
        cache.stat().st_size,
        1_725_000_000,
        222_333_444,
    )


def test_verify_index_identity_rejects_sidecar_for_another_cache(tmp_path: Path) -> None:
    cache = _write_fixture(tmp_path, lemma_size_delta=1)
    with pytest.raises(SystemExit, match="describes cache stamp"):
        MODULE.verify_index_identity(cache)


def test_package_command_emits_release_with_source_stamp(tmp_path: Path) -> None:
    import json
    import shutil
    import subprocess

    if shutil.which("zstd") is None:
        pytest.skip("zstd is required")
    cache = _write_fixture(tmp_path)
    output = tmp_path / "release"
    result = subprocess.run(
        [
            "python3",
            str(SCRIPT),
            "--cache",
            str(cache),
            "--output-dir",
            str(output),
            "--release-tag",
            "test-v2",
            "--compression-level",
            "1",
        ],
        text=True,
        capture_output=True,
        check=True,
    )

    manifest = json.loads((output / "opencorpora-morph-cache-v2.manifest.json").read_text())
    assert manifest["release_tag"] == "test-v2"
    assert manifest["cache_source_stamp"] == {
        "bytes": cache.stat().st_size,
        "modified_secs": 1_725_000_000,
        "modified_nanos": 222_333_444,
    }
    assert len(manifest["assets"]) == 3
    assert "RLI3/RLL1 bind to the RLM2 source stamp" in (
        output / "RELEASE_NOTES.md"
    ).read_text()
    printed = json.loads(result.stdout)
    assert printed["release_tag"] == "test-v2"
