from __future__ import annotations

import json
import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
EXAMPLE = ROOT / "examples/check_jsonl_client.py"
ORTHOS = ROOT / "target/debug/orthos"
DEMO = ROOT / "data/lexicon/demo_morph.tsv"


def test_check_jsonl_python_client_example_handles_multiline_document() -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    result = subprocess.run(
        [
            "python3",
            str(EXAMPLE),
            "--binary",
            str(ORTHOS),
            "--morph-lexicon",
            str(DEMO),
            "--profile",
            "strict",
        ],
        cwd=ROOT,
        input="Первая строка.\nЯ незнаю.\n",
        text=True,
        capture_output=True,
        check=True,
    )
    row = json.loads(result.stdout)
    assert row["document"] == 1
    assert any(issue["rule_id"].startswith("ru.orthography.ne_") for issue in row["issues"])


def test_check_jsonl_python_client_can_fail_closed_on_demo_morphology() -> None:
    subprocess.run(["cargo", "build", "--quiet", "--bin", "orthos"], cwd=ROOT, check=True)
    result = subprocess.run(
        [
            "python3",
            str(EXAMPLE),
            "--binary",
            str(ORTHOS),
            "--morph-lexicon",
            str(DEMO),
            "--require-production",
            "Текст.",
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
    )
    assert result.returncode != 0
    assert "production morphology" in result.stderr.lower()
