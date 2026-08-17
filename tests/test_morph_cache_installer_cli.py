from __future__ import annotations

import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
INSTALLER = ROOT / "scripts/setup/install_morph_cache.sh"


def test_installer_rejects_unsafe_release_tag_before_download(tmp_path: Path) -> None:
    result = subprocess.run(
        [str(INSTALLER), "--version", "../../escape"],
        cwd=tmp_path,
        text=True,
        capture_output=True,
    )
    assert result.returncode == 2
    assert "invalid morphology release tag" in result.stderr


def test_installer_check_tools_has_no_download_or_destination_side_effects(tmp_path: Path) -> None:
    dest = tmp_path / "dest"
    cache = tmp_path / "cache"
    result = subprocess.run(
        [
            str(INSTALLER),
            "--check-tools",
            "--dest",
            str(dest),
            "--cache-dir",
            str(cache),
        ],
        text=True,
        capture_output=True,
        check=True,
    )
    assert "prerequisites: ready" in result.stdout
    assert not dest.exists()
    assert not cache.exists()
