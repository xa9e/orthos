from __future__ import annotations

import importlib.util
from pathlib import Path


MODULE_PATH = Path(__file__).resolve().parents[2] / "scripts/dev/project_health_ci.py"
SPEC = importlib.util.spec_from_file_location("project_health_ci", MODULE_PATH)
assert SPEC is not None and SPEC.loader is not None
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)


def test_ci_workflow_errors_require_workflow_and_all_verification_markers(tmp_path: Path) -> None:
    missing = MODULE.ci_workflow_errors(tmp_path)
    assert missing == [".github/workflows/ci.yml: required CI workflow is missing"]

    path = tmp_path / ".github/workflows/ci.yml"
    path.parent.mkdir(parents=True)
    path.write_text("name: ci\n")
    errors = MODULE.ci_workflow_errors(tmp_path)
    assert len(errors) == len(MODULE.CI_REQUIRED_MARKERS)

    path.write_text("\n".join(MODULE.CI_REQUIRED_MARKERS) + "\n")
    assert MODULE.ci_workflow_errors(tmp_path) == []
