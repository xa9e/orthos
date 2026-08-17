from __future__ import annotations

import os
import shutil
from pathlib import Path

import pytest

from tests.test_morph_cache_installer import _assert_installed, _run_installer, _write_mock_release


@pytest.mark.skipif(shutil.which("openssl") is None, reason="openssl is not installed")
def test_installer_supports_openssl_sha256_provider(tmp_path: Path) -> None:
    release, work = tmp_path / "release", tmp_path / "work"
    cache, dest = tmp_path / "cache", tmp_path / "dest"
    release.mkdir(); work.mkdir()
    payloads = _write_mock_release(release)
    env = os.environ.copy()
    env["ORTHOS_SHA256_TOOL"] = "openssl"

    result = _run_installer(work, release, dest, cache, env=env)

    assert result.returncode == 0
    _assert_installed(dest, payloads)
