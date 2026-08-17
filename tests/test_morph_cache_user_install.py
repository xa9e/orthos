from __future__ import annotations

import os
import subprocess
from pathlib import Path

from tests.test_morph_cache_installer import INSTALLER, _assert_installed, _write_mock_release


def test_user_install_uses_xdg_data_and_cache_directories(tmp_path: Path) -> None:
    release = tmp_path / "release"
    work = tmp_path / "work"
    release.mkdir()
    work.mkdir()
    payloads = _write_mock_release(release)
    xdg_data = tmp_path / "xdg-data"
    xdg_cache = tmp_path / "xdg-cache"
    env = os.environ.copy()
    env.update({"XDG_DATA_HOME": str(xdg_data), "XDG_CACHE_HOME": str(xdg_cache)})

    result = subprocess.run(
        [str(INSTALLER), "--user", "--base-url", release.as_uri()],
        cwd=work,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    dest = xdg_data / "orthos/lexicon"
    _assert_installed(dest, payloads)
    assert (xdg_cache / "orthos/morph-cache-v2/SHA256SUMS").is_file()
    assert "per-user cache discovery is automatic" in result.stdout


def test_user_install_falls_back_to_home_when_xdg_is_unset(tmp_path: Path) -> None:
    release = tmp_path / "release"
    work = tmp_path / "work"
    release.mkdir()
    work.mkdir()
    payloads = _write_mock_release(release)
    home = tmp_path / "home"
    home.mkdir()
    env = os.environ.copy()
    env.pop("XDG_DATA_HOME", None)
    env.pop("XDG_CACHE_HOME", None)
    env["HOME"] = str(home)

    subprocess.run(
        [str(INSTALLER), "--user", "--base-url", release.as_uri()],
        cwd=work,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    _assert_installed(home / ".local/share/orthos/lexicon", payloads)
    assert (home / ".cache/orthos/morph-cache-v2/SHA256SUMS").is_file()


def test_user_install_rejects_explicit_destination(tmp_path: Path) -> None:
    env = os.environ.copy()
    env["XDG_DATA_HOME"] = str(tmp_path / "data")
    result = subprocess.run(
        [str(INSTALLER), "--user", "--dest", str(tmp_path / "dest")],
        env=env,
        text=True,
        capture_output=True,
    )
    assert result.returncode == 2
    assert "--user cannot be combined with --dest" in result.stderr


def test_user_install_ignores_relative_xdg_paths(tmp_path: Path) -> None:
    release = tmp_path / "release"
    work = tmp_path / "work"
    home = tmp_path / "home"
    release.mkdir(); work.mkdir(); home.mkdir()
    payloads = _write_mock_release(release)
    env = os.environ.copy()
    env.update({"HOME": str(home), "XDG_DATA_HOME": "relative-data", "XDG_CACHE_HOME": "relative-cache"})

    subprocess.run(
        [str(INSTALLER), "--user", "--base-url", release.as_uri()],
        cwd=work,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )

    _assert_installed(home / ".local/share/orthos/lexicon", payloads)
    assert (home / ".cache/orthos/morph-cache-v2/SHA256SUMS").is_file()
    assert not (work / "relative-data").exists()
