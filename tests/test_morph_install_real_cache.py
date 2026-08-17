from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
from pathlib import Path

import pytest


ROOT = Path(__file__).resolve().parents[1]
ORTHOS = ROOT / "target/debug/orthos"
pytestmark = pytest.mark.skipif(
    shutil.which("zstd") is None,
    reason="real morphology release fixture needs zstd",
)


def _compress(source: Path, destination: Path) -> None:
    subprocess.run(
        ["zstd", "-q", "-f", str(source), "-o", str(destination)],
        check=True,
    )


def test_morph_install_uses_a_real_compiled_cache_for_normal_checks(tmp_path: Path) -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    raw = tmp_path / "tiny.tsv"
    raw.write_text(
        "мама\tмама\tNOUN\tgender=fem|number=sing|case=nom\n"
        "дом\tдом\tNOUN\tgender=masc|number=sing|case=nom\n",
        encoding="utf-8",
    )
    built = tmp_path / "tiny.bincache"
    subprocess.run(
        [
            str(ORTHOS),
            "compile-lexicon",
            "--input",
            str(raw),
            "--output",
            str(built),
            "--with-indexes",
        ],
        cwd=tmp_path,
        check=True,
        text=True,
        capture_output=True,
    )

    release = tmp_path / "release"
    release.mkdir()
    mapping = {
        built: release / "opencorpora.rlm2.bincache.zst",
        Path(f"{built}.idx"): release / "opencorpora.rli3.idx.zst",
        Path(f"{built}.lidx"): release / "opencorpora.rll1.lidx.zst",
    }
    checksums: list[str] = []
    for source, destination in mapping.items():
        _compress(source, destination)
        digest = hashlib.sha256(destination.read_bytes()).hexdigest()
        checksums.append(f"{digest}  {destination.name}\n")
    (release / "SHA256SUMS").write_text("".join(checksums))

    data_home, cache_home = tmp_path / "data", tmp_path / "cache"
    env = os.environ.copy()
    env["XDG_DATA_HOME"] = str(data_home)
    env["XDG_CACHE_HOME"] = str(cache_home)
    env.pop("ORTHOS_HOME", None)
    env.pop("ORTHOS_MORPH_CACHE", None)
    # The CLI command promises a per-user destination even when a shell has an
    # installer-only checkout destination override left over.
    env["ORTHOS_MORPH_CACHE_DEST"] = str(tmp_path / "must-not-be-used")

    installed = subprocess.run(
        [str(ORTHOS), "morph-install", "--base-url", release.as_uri()],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )
    assert "Production ready: yes" in installed.stdout
    assert "Indexes ready: yes" in installed.stdout
    assert (data_home / "orthos/lexicon/opencorpora.bincache").is_file()
    assert not (tmp_path / "must-not-be-used/opencorpora.bincache").exists()

    document = tmp_path / "document.txt"
    document.write_text("Я незнаю.\n", encoding="utf-8")
    checked = subprocess.run(
        [str(ORTHOS), "check", str(document), "--profile", "strict", "--format", "json"],
        cwd=tmp_path,
        env=env,
        text=True,
        capture_output=True,
        check=True,
    )
    import json

    issues = json.loads(checked.stdout)
    assert any(issue["rule_id"].startswith("ru.orthography.ne_") for issue in issues)
    assert "failed to load default morph cache" not in checked.stderr
