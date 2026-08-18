from __future__ import annotations

import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def test_cargo_package_contains_embedded_resources_without_local_morphology_state() -> None:
    result = subprocess.run(
        ["cargo", "package", "--allow-dirty", "--list"],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=True,
    )
    files = set(result.stdout.splitlines())

    assert "LICENSE" in files
    assert "build.rs" in files
    assert "data/lexicon/demo_morph.tsv" in files
    assert "data/config/orthos-config.schema.json" in files
    assert "data/protocol/orthos-machine-v1.schema.json" in files
    assert "docs/AUTOMATION.md" in files
    assert "docs/AUTOMATION.ru.md" in files
    assert "examples/check_jsonl_client.py" in files
    assert "requirements-dev.txt" in files
    assert "scripts/setup/install_morph_cache.sh" in files
    assert any(path.startswith("rules/") and path.endswith(".yaml") for path in files)

    forbidden = [
        path
        for path in files
        if path.startswith(".cache/")
        or path.startswith("target/")
        or path.endswith(".bincache")
        or path.endswith(".bincache.idx")
        or path.endswith(".bincache.lidx")
        or path.endswith(".bincache.version")
    ]
    assert forbidden == []
