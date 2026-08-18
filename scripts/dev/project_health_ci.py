"""Repository-health checks for the committed GitHub Actions verification workflow."""

from __future__ import annotations

from pathlib import Path


CI_WORKFLOW = Path(".github/workflows/ci.yml")
CI_REQUIRED_MARKERS = (
    "push:",
    "pull_request:",
    "persist-credentials: false",
    "rustup toolchain install 1.91.0",
    "cargo fmt --check",
    "cargo clippy --all-targets --all-features -- -D warnings",
    "cargo test --locked --all-targets --all-features",
    "cargo audit",
    ".venv/bin/python -m pytest -q",
    ".venv/bin/python scripts/dev/project_health.py",
    "cargo package --locked",
    "./scripts/dev/package_smoke.sh",
    "git status --porcelain --untracked-files=all",
)


def ci_workflow_errors(root: Path) -> list[str]:
    path = root / CI_WORKFLOW
    if not path.is_file():
        return [f"{CI_WORKFLOW}: required CI workflow is missing"]
    text = path.read_text(encoding="utf-8", errors="ignore")
    return [
        f"{CI_WORKFLOW}: required verification marker is missing: {marker}"
        for marker in CI_REQUIRED_MARKERS
        if marker not in text
    ]
