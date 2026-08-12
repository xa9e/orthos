from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, ROOT, read_jsonl, run_cmd


class GenericPairImporterSmokeTests(unittest.TestCase):
    def test_generic_pair_importer_reports_common_schema(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "custom.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/gec_pairs_to_jsonl.py",
                "testdata/custom/smoke.tsv",
                str(output),
                "--dataset",
                "custom-smoke",
                "--source-col",
                "2",
                "--target-col",
                "3",
                "--skip-header",
                "--label",
                "smoke",
            )
            records = read_jsonl(output)
        self.assertEqual(len(records), 3)
        self.assertEqual(records[0]["dataset"], "custom-smoke")
        self.assertEqual(records[0]["labels"], ["smoke"])
        self.assertEqual(records[0]["metadata"], {"source_row": 2})

    def test_generic_pair_importer_rejects_short_rows(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            source = tmp / "broken.tsv"
            output = tmp / "broken.jsonl"
            source.write_text("только один столбец\n", encoding="utf-8")
            proc = subprocess.run(
                [
                    PYTHON,
                    "scripts/import/gec_pairs_to_jsonl.py",
                    str(source),
                    str(output),
                    "--dataset",
                    "broken",
                ],
                cwd=ROOT,
                text=True,
                capture_output=True,
                check=False,
                timeout=60,
            )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("expected at least 2 columns", proc.stderr)
