from pathlib import Path
import shutil
import subprocess

import pytest

from scripts.eval.archive_checker import archive_paths, compress, restore, snapshot

pytestmark = pytest.mark.skipif(shutil.which("zstd") is None, reason="requires zstd CLI")


def make_checker(path: Path) -> dict:
    path.write_bytes(b"\x7fELF" + b"fake checker bytes" * 10000)
    path.chmod(0o700)
    return snapshot(path)


def test_round_trip_and_repeated_restore(tmp_path):
    path = tmp_path / "orthos-before"
    expected = make_checker(path)
    assert compress(path) > 0
    assert not path.exists()
    restore(path)
    assert snapshot(path) == expected
    restore(path)
    assert compress(path) > 0
    restore(path)
    assert snapshot(path) == expected


def test_corrupt_archive_does_not_remove_original(tmp_path):
    path = tmp_path / "orthos-before"
    expected = make_checker(path)
    compress(path)
    restore(path)
    archive, _ = archive_paths(path)
    archive.write_bytes(b"invalid")
    with pytest.raises(ValueError, match="verification failed"):
        compress(path)
    assert snapshot(path) == expected


def test_interrupted_publication_recovers(tmp_path):
    path = tmp_path / "orthos-before"
    expected = make_checker(path)
    archive, sidecar = archive_paths(path)
    subprocess.run(["zstd", "-q", "-o", str(archive), "--", str(path)], check=True)
    assert not sidecar.exists()
    compress(path)
    restore(path)
    assert snapshot(path) == expected


def test_reject_non_elf(tmp_path):
    path = tmp_path / "dictionary"
    path.write_bytes(b"dictionary")
    with pytest.raises(ValueError, match="not an ELF"):
        compress(path)
    assert path.read_bytes() == b"dictionary"


def test_restore_rejects_existing_different_binary(tmp_path):
    path = tmp_path / "orthos-before"
    make_checker(path)
    compress(path)
    path.write_bytes(b"\x7fELFother")
    with pytest.raises(ValueError, match="mismatch"):
        restore(path)
    assert path.read_bytes() == b"\x7fELFother"
