from __future__ import annotations

import re
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github/workflows/ci.yml"


def test_ci_workflow_tracks_declared_msrv_and_required_quality_gates() -> None:
    cargo = tomllib.loads((ROOT / "Cargo.toml").read_text())
    msrv = cargo["package"]["rust-version"]
    text = WORKFLOW.read_text()

    match = re.search(r"rustup toolchain install ([0-9.]+)", text)
    assert match, "CI workflow must install an explicit Rust toolchain"
    assert match.group(1).rstrip(".0") == msrv.rstrip(".0")

    for required in [
        "sudo apt-get install --yes --no-install-recommends zstd shellcheck",
        "find scripts -type f -name '*.sh' -print0 | xargs -0 shellcheck",
        "cargo fmt --check",
        "cargo clippy --all-targets --all-features -- -D warnings",
        "cargo test --locked --all-targets --all-features",
        "cargo install cargo-audit --locked --version 0.22.2 --no-default-features",
        "cargo audit",
        ".venv/bin/python -m pip install --disable-pip-version-check --requirement requirements-dev.txt",
        ".venv/bin/python -m pytest -q",
        ".venv/bin/python scripts/dev/project_health.py",
        "cargo package --locked",
        'git status --porcelain --untracked-files=all',
    ]:
        assert required in text, f"missing CI gate: {required}"

    assert re.search(r"uses: actions/checkout@[0-9a-f]{40}\s+# v7(?:\.\d+){0,2}", text)
    assert "persist-credentials: false" in text
    assert re.search(r"uses: actions/cache@[0-9a-f]{40}\s+# v6(?:\.\d+){0,2}", text)
    assert "permissions:\n  contents: read" in text
    assert "timeout-minutes:" in text
