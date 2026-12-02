#!/usr/bin/env python3
"""Losslessly archive or restore an evaluation checker with verified SHA-256."""
from __future__ import annotations

import argparse
import hashlib
import fcntl
import json
import os
import stat
import subprocess
import tempfile
from pathlib import Path
from contextlib import contextmanager


def digest(stream) -> str:
    return hashlib.file_digest(stream, "sha256").hexdigest()


def snapshot(path: Path) -> dict:
    info = path.lstat()
    if not stat.S_ISREG(info.st_mode):
        raise ValueError(f"not a regular file: {path}")
    with path.open("rb") as source:
        if source.read(4) != b"\x7fELF":
            raise ValueError(f"not an ELF checker: {path}")
        source.seek(0)
        checksum = digest(source)
    return {"original": path.name, "sha256": checksum, "size": info.st_size,
            "mode": oct(stat.S_IMODE(info.st_mode))}


def archive_paths(path: Path) -> tuple[Path, Path]:
    archive = path.with_name(path.name + ".zst")
    return archive, archive.with_name(archive.name + ".json")


def verify(path: Path, metadata: dict) -> None:
    if snapshot(path) != metadata:
        raise ValueError(f"checker metadata or checksum mismatch: {path}")


def verify_archive(archive: Path, metadata: dict) -> None:
    with subprocess.Popen(["zstd", "-q", "-dc", "--", str(archive)], stdout=subprocess.PIPE) as proc:
        assert proc.stdout is not None
        checksum = hashlib.sha256()
        size = 0
        for block in iter(lambda: proc.stdout.read(1024 * 1024), b""):
            checksum.update(block)
            size += len(block)
        if proc.wait() != 0 or checksum.hexdigest() != metadata["sha256"] or size != metadata["size"]:
            raise ValueError(f"archive verification failed: {archive}")


def sync_file(path: Path) -> None:
    with path.open("rb") as file:
        os.fsync(file.fileno())


def sync_directory(path: Path) -> None:
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


@contextmanager
def directory_lock(directory: Path):
    # Serialize archive operations in this directory, including restore.
    # Lock the directory inode itself; there is no stale lock file.
    fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        yield
    finally:
        os.close(fd)


def publish(staged: Path, destination: Path) -> None:
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(destination)
    staged.rename(destination)


def compress(path: Path) -> int:
    with directory_lock(path.parent):
        return _compress(path)


def _compress(path: Path) -> int:
    metadata = snapshot(path)
    archive, sidecar = archive_paths(path)
    if archive.is_symlink() or sidecar.is_symlink():
        raise ValueError("refusing symlink archive or metadata")
    if sidecar.exists() and json.loads(sidecar.read_text()) != metadata:
        raise ValueError(f"existing archive metadata differs: {archive}")
    with tempfile.TemporaryDirectory(prefix=".archive-", dir=path.parent) as staging:
        if archive.exists():
            verify_archive(archive, metadata)
        else:
            staged = Path(staging) / archive.name
            subprocess.run(["zstd", "-q", "-3", "-T1", "-o", str(staged), "--", str(path)], check=True)
            verify_archive(staged, metadata)
            # Publish without overwriting an existing archive.
            publish(staged, archive)
        if not sidecar.exists():
            staged_meta = Path(staging) / sidecar.name
            staged_meta.write_text(json.dumps(metadata, indent=2) + "\n")
            publish(staged_meta, sidecar)
        sync_file(archive)
        sync_file(sidecar)
        sync_directory(path.parent)
    verify(path, metadata)
    path.unlink()
    sync_directory(path.parent)
    return metadata["size"] - archive.stat().st_size


def restore(path: Path) -> None:
    with directory_lock(path.parent):
        _restore(path)


def _restore(path: Path) -> None:
    archive, sidecar = archive_paths(path)
    if archive.is_symlink() or sidecar.is_symlink():
        raise ValueError("refusing symlink archive or metadata")
    metadata = json.loads(sidecar.read_text())
    if metadata["original"] != path.name:
        raise ValueError(f"archive filename mismatch: {sidecar}")
    if path.exists() or path.is_symlink():
        verify(path, metadata)
        return
    with tempfile.TemporaryDirectory(prefix=".restore-", dir=path.parent) as staging:
        staged = Path(staging) / path.name
        with staged.open("wb") as output:
            subprocess.run(["zstd", "-q", "-dc", "--", str(archive)], stdout=output, check=True)
        staged.chmod(int(metadata["mode"], 8))
        verify(staged, metadata)
        sync_file(staged)
        publish(staged, path)
        sync_directory(path.parent)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("compress", "restore"))
    parser.add_argument("paths", nargs="+", type=Path, help="Original checker paths (without .zst)")
    args = parser.parse_args()
    for path in args.paths:
        if args.action == "compress":
            print(f"{path}: saved {compress(path)} bytes", flush=True)
        else:
            restore(path)
            print(f"{path}: restored and verified", flush=True)


if __name__ == "__main__":
    main()
