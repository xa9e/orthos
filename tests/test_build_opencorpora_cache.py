from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/release/build_opencorpora_cache.py"
SPEC = importlib.util.spec_from_file_location("build_opencorpora_cache", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def test_compile_command_emits_native_indexes() -> None:
    assert MODULE.compile_cache_command(
        Path("orthos"), Path("sorted.tsv"), Path("opencorpora.bincache")
    ) == [
        "orthos",
        "compile-lexicon",
        "--input",
        "sorted.tsv",
        "--output",
        "opencorpora.bincache",
        "--sorted-tsv",
        "--with-indexes",
    ]


def test_verify_command_requires_production_and_indexes() -> None:
    command = MODULE.verify_cache_command(Path("orthos"), Path("opencorpora.bincache"))
    assert command[-2:] == ["--require-production", "--require-indexes"]


def test_cache_component_metadata_validates_magic(tmp_path: Path) -> None:
    cache = tmp_path / "cache.idx"
    cache.write_bytes(b"RLI3fixture")
    metadata = MODULE.cache_component_metadata(cache, b"RLI3")
    assert metadata["magic"] == "RLI3"
    assert metadata["bytes"] == len(b"RLI3fixture")
    assert len(metadata["sha256"]) == 64

    with pytest.raises(SystemExit, match="unexpected compiled cache component magic"):
        MODULE.cache_component_metadata(cache, b"RLL1")
