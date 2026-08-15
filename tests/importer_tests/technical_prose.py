from __future__ import annotations

import json
import subprocess
import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, run_cmd


class TechnicalProseImporterTests(unittest.TestCase):
    def test_imports_only_manifested_clean_prose_with_provenance(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "technical.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/technical_prose.py",
                "--input",
                "testdata/fixtures/import/technical-prose",
                "--output",
                str(output),
            )
            records = [json.loads(line) for line in output.read_text(encoding="utf-8").splitlines()]

        self.assertEqual(len(records), 4)
        self.assertTrue(all(record["input"] == record["correction"] for record in records))
        self.assertTrue(all(record["metadata"]["expected_rule_ids"] == [] for record in records))
        self.assertTrue(all(record["metadata"]["license"] == "CC0-1.0" for record in records))
        self.assertTrue(all(record["metadata"]["source_url"].startswith("https://") for record in records))
        self.assertIn("technical:prose", {label for record in records for label in record["labels"]})

    def test_rejects_unacknowledged_clean_reference(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            root = Path(tmpdir)
            (root / "doc.md").write_text("Русский технический текст достаточно длинный.", encoding="utf-8")
            (root / "orthos-technical-corpus.json").write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "dataset": "bad",
                        "sources": [
                            {
                                "path": "doc.md",
                                "license": "MIT",
                                "source_url": "https://example.invalid/doc",
                                "clean_reference": False,
                            }
                        ],
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
            output = root / "out.jsonl"
            with self.assertRaises(subprocess.CalledProcessError) as raised:
                run_cmd(
                    PYTHON,
                    "scripts/import/technical_prose.py",
                    "--input",
                    str(root),
                    "--output",
                    str(output),
                )
        self.assertIn("clean_reference=true", raised.exception.stderr)
