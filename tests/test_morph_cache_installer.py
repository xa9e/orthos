from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
INSTALLER = ROOT / "scripts/setup/install_morph_cache.sh"
REQUIRED_TOOLS = ("bash", "curl", "zstd")
SHA256_TOOLS = ("sha256sum", "shasum", "openssl")
PRIMARY_ASSET = "opencorpora.rlm2.bincache.zst"
FORM_INDEX_ASSET = "opencorpora.rli3.idx.zst"
LEMMA_INDEX_ASSET = "opencorpora.rll1.lidx.zst"
SOURCE_SECS = 1_725_000_000
SOURCE_NANOS = 123_456_789
def _index_payload(magic: bytes, primary_size: int) -> bytes:
    header = [
        magic,
        primary_size.to_bytes(8, "little"),
        SOURCE_SECS.to_bytes(8, "little"),
        SOURCE_NANOS.to_bytes(4, "little"),
        (65_536).to_bytes(4, "little"),
        (0).to_bytes(4, "little"),  # entry/record count
    ]
    if magic == b"RLI3":
        header.append((4).to_bytes(8, "little"))  # valid in-cache metadata offset
    return b"".join(header) + (b"\0" * (65_536 * 12))

pytestmark = pytest.mark.skipif(
    any(shutil.which(tool) is None for tool in REQUIRED_TOOLS)
    or all(shutil.which(tool) is None for tool in SHA256_TOOLS),
    reason="morph cache installer test requires bash, curl, zstd, and a SHA-256 tool",
)
def _write_mock_release(release: Path, *, bad_magic_asset: str | None = None, lemma_size_delta: int = 0, primary: bytes = b"RLM2-test-cache\n") -> dict[str, bytes]:
    payloads = {
        PRIMARY_ASSET: primary,
        FORM_INDEX_ASSET: _index_payload(b"RLI3", len(primary)),
        LEMMA_INDEX_ASSET: _index_payload(b"RLL1", len(primary) + lemma_size_delta),
    }
    if bad_magic_asset is not None:
        payloads[bad_magic_asset] = b"BAD!" + payloads[bad_magic_asset][4:]

    checksum_lines: list[str] = []
    source_ns = SOURCE_SECS * 1_000_000_000 + SOURCE_NANOS
    transport_ns = (SOURCE_SECS + 10) * 1_000_000_000 + 987_654_321
    for asset, payload in payloads.items():
        raw = release / asset.removesuffix(".zst")
        raw.write_bytes(payload)
        if asset == PRIMARY_ASSET:
            os.utime(raw, ns=(source_ns, source_ns))
        compressed = release / asset
        subprocess.run(
            ["zstd", "-q", "-f", str(raw), "-o", str(compressed)],
            check=True,
        )
        # Make transport metadata deliberately differ from the RLM2 source stamp
        # embedded in RLI3/RLL1. The installer must restore the source stamp.
        os.utime(compressed, ns=(transport_ns, transport_ns))
        raw.unlink()
        digest = hashlib.sha256(compressed.read_bytes()).hexdigest()
        checksum_lines.append(f"{digest}  {asset}\n")
    (release / "SHA256SUMS").write_text("".join(checksum_lines))
    return payloads
def _run_installer(
    work: Path,
    release: Path,
    dest: Path,
    cache: Path,
    *,
    check: bool = True,
    env: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            str(INSTALLER),
            "--base-url",
            release.as_uri(),
            "--dest",
            str(dest),
            "--cache-dir",
            str(cache),
        ],
        cwd=work,
        text=True,
        capture_output=True,
        check=check,
        env=env,
    )
def _assert_installed(
    dest: Path, payloads: dict[str, bytes], version: str = "morph-cache-v2"
) -> None:
    primary = dest / "opencorpora.bincache"
    assert primary.read_bytes() == payloads[PRIMARY_ASSET]
    assert (dest / "opencorpora.bincache.idx").read_bytes() == payloads[FORM_INDEX_ASSET]
    assert (dest / "opencorpora.bincache.lidx").read_bytes() == payloads[LEMMA_INDEX_ASSET]
    stat = primary.stat()
    assert stat.st_mtime_ns == SOURCE_SECS * 1_000_000_000 + SOURCE_NANOS
    assert (dest / "opencorpora.bincache.version").read_text().strip() == version
def test_installer_is_cwd_independent_and_reuses_verified_downloads(tmp_path: Path) -> None:
    release = tmp_path / "release"
    work = tmp_path / "unrelated-cwd"
    cache = tmp_path / "download-cache"
    release.mkdir()
    work.mkdir()
    payloads = _write_mock_release(release)

    first_dest = tmp_path / "first"
    first = _run_installer(work, release, first_dest, cache)
    assert "installed OpenCorpora morphology cache" in first.stdout
    _assert_installed(first_dest, payloads)

    second_dest = tmp_path / "second"
    second = _run_installer(work, release, second_dest, cache)
    assert second.stderr.count("using verified cached") == 3
    _assert_installed(second_dest, payloads)
def test_installer_redownloads_a_corrupted_download_cache_asset(tmp_path: Path) -> None:
    release = tmp_path / "release"
    work = tmp_path / "work"
    cache = tmp_path / "cache"
    release.mkdir()
    work.mkdir()
    payloads = _write_mock_release(release)

    _run_installer(work, release, tmp_path / "first", cache)
    corrupted = cache / "opencorpora.rli3.idx.zst"
    corrupted.write_bytes(b"corrupt cached download")

    dest = tmp_path / "second"
    result = _run_installer(work, release, dest, cache)
    assert result.stderr.count("using verified cached") == 2
    assert "downloading opencorpora.rli3.idx.zst" in result.stderr
    _assert_installed(dest, payloads)
def test_installer_rejects_bad_native_magic_before_replacing_active_files(tmp_path: Path) -> None:
    release, work = tmp_path / "release", tmp_path / "work"
    cache, dest = tmp_path / "cache", tmp_path / "dest"
    release.mkdir(); work.mkdir()
    dest.mkdir()
    _write_mock_release(release, bad_magic_asset=LEMMA_INDEX_ASSET)

    existing = {
        "opencorpora.bincache": b"RLM2-existing-cache\n",
        "opencorpora.bincache.idx": b"RLI3-existing-index\n",
        "opencorpora.bincache.lidx": b"RLL1-existing-index\n",
    }
    for name, data in existing.items():
        (dest / name).write_bytes(data)
    (dest / "opencorpora.bincache.version").write_text("old-release\n")

    result = _run_installer(work, release, dest, cache, check=False)
    assert result.returncode != 0
    assert "unexpected format magic" in result.stderr
    for name, data in existing.items():
        assert (dest / name).read_bytes() == data
    assert (dest / "opencorpora.bincache.version").read_text() == "old-release\n"
    assert not list(dest.glob(".opencorpora-install.*"))
def test_installer_checksum_failure_preserves_active_files(tmp_path: Path) -> None:
    release = tmp_path / "release"
    work = tmp_path / "work"
    cache = tmp_path / "cache"
    dest = tmp_path / "dest"
    release.mkdir()
    work.mkdir()
    dest.mkdir()
    _write_mock_release(release)

    # Tamper after SHA256SUMS was written: the downloaded artifact must be
    # rejected before any active morphology file is staged or replaced.
    (release / "opencorpora.rlm2.bincache.zst").write_bytes(b"tampered")
    sentinel = b"RLM2-active-cache\n"
    (dest / "opencorpora.bincache").write_bytes(sentinel)

    result = _run_installer(work, release, dest, cache, check=False)
    assert result.returncode != 0
    assert "checksum mismatch" in result.stderr
    assert (dest / "opencorpora.bincache").read_bytes() == sentinel
    assert not list(dest.glob(".opencorpora-install.*"))
def test_default_destination_and_download_cache_are_anchored_to_script_checkout(
    tmp_path: Path,
) -> None:
    release = tmp_path / "release"
    release.mkdir()
    payloads = _write_mock_release(release)

    checkout = tmp_path / "copied-checkout"
    copied_installer = checkout / "scripts/setup/install_morph_cache.sh"
    copied_installer.parent.mkdir(parents=True)
    shutil.copy2(INSTALLER, copied_installer)
    work = tmp_path / "unrelated-cwd"
    work.mkdir()
    result = subprocess.run(
        [str(copied_installer), "--base-url", release.as_uri()],
        cwd=work,
        text=True,
        capture_output=True,
        check=True,
    )

    dest = checkout / "data/lexicon"
    _assert_installed(dest, payloads)
    assert (checkout / ".cache/morph-cache-v2/SHA256SUMS").is_file()
    assert not (work / "data/lexicon/opencorpora.bincache").exists()
    assert "verify after building with:" in result.stdout
def test_installer_rejects_mismatched_index_stamp_before_replacing_active_files(
    tmp_path: Path,
) -> None:
    release = tmp_path / "release"
    work = tmp_path / "work"
    cache = tmp_path / "cache"
    dest = tmp_path / "dest"
    release.mkdir()
    work.mkdir()
    dest.mkdir()
    _write_mock_release(release, lemma_size_delta=1)

    existing = {
        "opencorpora.bincache": b"RLM2-existing-cache\n",
        "opencorpora.bincache.idx": b"RLI3-existing-index\n",
        "opencorpora.bincache.lidx": b"RLL1-existing-index\n",
    }
    for name, data in existing.items():
        (dest / name).write_bytes(data)
    (dest / "opencorpora.bincache.version").write_text("old-release\n")

    result = _run_installer(work, release, dest, cache, check=False)
    assert result.returncode != 0
    assert "do not describe the same RLM2 source" in result.stderr
    for name, data in existing.items():
        assert (dest / name).read_bytes() == data
    assert (dest / "opencorpora.bincache.version").read_text() == "old-release\n"
    assert not list(dest.glob(".opencorpora-install.*"))

def test_version_option_does_not_override_explicit_base_url(tmp_path: Path) -> None:
    release, work = tmp_path / "release", tmp_path / "work"
    dest, cache = tmp_path / "dest", tmp_path / "cache"
    release.mkdir(); work.mkdir()
    payloads = _write_mock_release(release)

    result = subprocess.run(
        [
            str(INSTALLER),
            "--base-url",
            release.as_uri(),
            "--version",
            "some-other-tag",
            "--dest",
            str(dest),
            "--cache-dir",
            str(cache),
        ],
        cwd=work,
        text=True,
        capture_output=True,
        check=True,
    )

    assert "installed OpenCorpora morphology cache" in result.stdout
    _assert_installed(dest, payloads, "some-other-tag")

def test_installer_can_restore_exact_cache_mtime_with_rust_fallback(tmp_path: Path) -> None:
    if shutil.which("rustc") is None:
        pytest.skip("rustc is required for portable mtime fallback")
    release = tmp_path / "release"
    work = tmp_path / "work"
    cache = tmp_path / "cache"
    dest = tmp_path / "dest"
    release.mkdir()
    work.mkdir()
    payloads = _write_mock_release(release)

    env = os.environ.copy()
    env["ORTHOS_FORCE_RUST_MTIME_HELPER"] = "1"
    result = _run_installer(work, release, dest, cache, env=env)

    assert result.returncode == 0
    _assert_installed(dest, payloads)

def test_installer_reads_little_endian_header_when_low_size_byte_is_zero(tmp_path: Path) -> None:
    release, work = tmp_path / "release", tmp_path / "work"
    cache, dest = tmp_path / "cache", tmp_path / "dest"
    release.mkdir(); work.mkdir()
    primary = b"RLM2" + b"x" * 252  # exactly 256 bytes: little-endian low byte is zero
    payloads = _write_mock_release(release, primary=primary)

    result = _run_installer(work, release, dest, cache)

    assert result.returncode == 0
    _assert_installed(dest, payloads)
