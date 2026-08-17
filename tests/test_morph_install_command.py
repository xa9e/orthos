from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
from pathlib import Path

import pytest

from tests.test_morph_cache_installer import _assert_installed, _write_mock_release


ROOT = Path(__file__).resolve().parents[1]
ORTHOS = ROOT / "target/debug/orthos"

pytestmark = pytest.mark.skipif(
    shutil.which("zstd") is None,
    reason="test fixture creation requires zstd",
)


def test_morph_install_populates_and_verifies_per_user_cache(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    release = tmp_path / "release"
    release.mkdir()
    payloads = _write_mock_release(release)
    data_home = tmp_path / "data"
    cache_home = tmp_path / "cache"
    home = tmp_path / "home"
    home.mkdir()
    env = os.environ.copy()
    env.update(
        {
            "HOME": str(home),
            "XDG_DATA_HOME": str(data_home),
            "XDG_CACHE_HOME": str(cache_home),
        }
    )
    env.pop("ORTHOS_HOME", None)
    env.pop("ORTHOS_MORPH_CACHE", None)
    # The installed CLI path must not depend on bash/curl/zstd or SHA utilities.
    empty_path = tmp_path / "empty-path"
    empty_path.mkdir()
    env["PATH"] = str(empty_path)

    result = subprocess.run(
        [
            str(ORTHOS),
            "morph-install",
            "--base-url",
            release.as_uri(),
        ],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    dest = data_home / "orthos/lexicon"
    _assert_installed(dest, payloads)
    assert "Production ready: yes" in result.stdout
    assert "Indexes ready: yes" in result.stdout
    assert f"Source: {dest / 'opencorpora.bincache'}" in result.stdout
    assert "per-user cache discovery is automatic" in result.stdout
    assert (cache_home / "orthos/morph-cache-v2/SHA256SUMS").is_file()


def test_morph_install_is_a_noop_when_default_user_cache_is_already_ready(tmp_path: Path) -> None:
    import struct

    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    data_home = tmp_path / "data"
    cache = data_home / "orthos/lexicon/opencorpora.bincache"
    cache.parent.mkdir(parents=True)
    cache.write_bytes(b"RLM2-existing-cache")
    stat = cache.stat()
    secs, nanos = divmod(stat.st_mtime_ns, 1_000_000_000)
    for suffix, magic in ((".idx", b"RLI3"), (".lidx", b"RLL1")):
        Path(f"{cache}{suffix}").write_bytes(
            struct.pack("<4sQQII", magic, stat.st_size, secs, nanos, 65_536)
        )
    Path(f"{cache}.version").write_text("morph-cache-v2\n")
    env = os.environ.copy()
    env["XDG_DATA_HOME"] = str(data_home)
    env.pop("ORTHOS_HOME", None)
    env.pop("ORTHOS_MORPH_CACHE", None)

    result = subprocess.run(
        [str(ORTHOS), "morph-install"],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    assert "already installed and indexed" in result.stdout
    assert "Production ready: yes" in result.stdout
    assert result.stderr == ""


def test_morph_install_warns_when_explicit_morphology_env_will_override_user_cache(
    tmp_path: Path,
) -> None:
    import struct

    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    data_home = tmp_path / "data"
    cache = data_home / "orthos/lexicon/opencorpora.bincache"
    cache.parent.mkdir(parents=True)
    cache.write_bytes(b"RLM2-existing-cache")
    stat = cache.stat()
    secs, nanos = divmod(stat.st_mtime_ns, 1_000_000_000)
    for suffix, magic in ((".idx", b"RLI3"), (".lidx", b"RLL1")):
        Path(f"{cache}{suffix}").write_bytes(
            struct.pack("<4sQQII", magic, stat.st_size, secs, nanos, 65_536)
        )
    Path(f"{cache}.version").write_text("morph-cache-v2\n")
    env = os.environ.copy()
    env["XDG_DATA_HOME"] = str(data_home)
    env["ORTHOS_MORPH_CACHE"] = str(tmp_path / "custom-cache")
    env.pop("ORTHOS_HOME", None)

    result = subprocess.run(
        [str(ORTHOS), "morph-install"],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    assert "already installed and indexed" in result.stdout
    assert "ORTHOS_MORPH_CACHE is set" in result.stderr


def test_morph_install_supports_explicit_destination_without_external_tools(
    tmp_path: Path,
) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    release = tmp_path / "release with spaces"
    release.mkdir()
    payloads = _write_mock_release(release)
    dest = tmp_path / "checkout-like/lexicon"
    empty_path = tmp_path / "empty-path"
    empty_path.mkdir()
    env = os.environ.copy()
    env["PATH"] = str(empty_path)
    env["XDG_CACHE_HOME"] = str(tmp_path / "cache")
    env["HOME"] = str(tmp_path / "home")

    result = subprocess.run(
        [
            str(ORTHOS),
            "morph-install",
            "--base-url",
            release.as_uri(),
            "--dest",
            str(dest),
            "--download-cache",
            str(tmp_path / "explicit-downloads"),
        ],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    _assert_installed(dest, payloads)
    assert (tmp_path / "explicit-downloads/SHA256SUMS").is_file()
    assert "custom destination:" in result.stdout
    assert "Production ready: yes" in result.stdout
    assert "Indexes ready: yes" in result.stdout


def test_morph_install_rejects_invalid_release_tag_before_network_access(
    tmp_path: Path,
) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    result = subprocess.run(
        [str(ORTHOS), "morph-install", "--version", "../not-a-tag"],
        cwd=tmp_path,
        text=True,
        capture_output=True,
    )
    assert result.returncode != 0
    assert "invalid morphology release tag" in result.stderr


def test_morph_install_checksum_failure_preserves_existing_destination(
    tmp_path: Path,
) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    release = tmp_path / "release"
    release.mkdir()
    _write_mock_release(release)
    (release / "opencorpora.rlm2.bincache.zst").write_bytes(b"tampered")
    dest = tmp_path / "lexicon"
    dest.mkdir()
    sentinel = b"RLM2-existing-cache\n"
    (dest / "opencorpora.bincache").write_bytes(sentinel)
    env = os.environ.copy()
    env["XDG_CACHE_HOME"] = str(tmp_path / "cache")
    env["HOME"] = str(tmp_path / "home")

    result = subprocess.run(
        [
            str(ORTHOS),
            "morph-install",
            "--base-url",
            release.as_uri(),
            "--dest",
            str(dest),
        ],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
    )

    assert result.returncode != 0
    assert "checksum mismatch" in result.stderr
    assert (dest / "opencorpora.bincache").read_bytes() == sentinel

def test_morph_install_rejects_truncated_native_index_before_activation(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    release = tmp_path / "release"
    release.mkdir()
    _write_mock_release(release)

    raw = tmp_path / "truncated.idx"
    raw.write_bytes(b"RLI3" + b"\0" * 36)
    archive = release / "opencorpora.rli3.idx.zst"
    subprocess.run(["zstd", "-q", "-f", str(raw), "-o", str(archive)], check=True)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    lines = (release / "SHA256SUMS").read_text().splitlines()
    lines = [
        f"{digest}  opencorpora.rli3.idx.zst"
        if line.endswith("  opencorpora.rli3.idx.zst")
        else line
        for line in lines
    ]
    (release / "SHA256SUMS").write_text("\n".join(lines) + "\n")

    dest = tmp_path / "lexicon"
    dest.mkdir()
    sentinel = {
        "opencorpora.bincache": b"RLM2-existing-cache\n",
        "opencorpora.bincache.idx": b"RLI3-existing-index\n",
        "opencorpora.bincache.lidx": b"RLL1-existing-index\n",
        "opencorpora.bincache.version": b"old-release\n",
    }
    for name, payload in sentinel.items():
        (dest / name).write_bytes(payload)

    env = os.environ.copy()
    env["XDG_CACHE_HOME"] = str(tmp_path / "cache")
    env["HOME"] = str(tmp_path / "home")
    result = subprocess.run(
        [
            str(ORTHOS),
            "morph-install",
            "--base-url",
            release.as_uri(),
            "--dest",
            str(dest),
        ],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
    )

    assert result.returncode != 0
    assert "is truncated" in result.stderr
    for name, payload in sentinel.items():
        assert (dest / name).read_bytes() == payload

