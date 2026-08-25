from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, read_jsonl, run_cmd


class GeraImporterTests(unittest.TestCase):
    def test_gera_import_preserves_clean_controls_and_byte_level_occurrences(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "gera.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/gera.py",
                "--input",
                "testdata/fixtures/import/gera",
                "--split",
                "dev",
                "--output",
                str(output),
            )
            rows = read_jsonl(output)

        self.assertEqual(len(rows), 3)
        clean = rows[0]
        self.assertEqual(clean["input"], "Возможность побывать на седьмом небе.")
        self.assertEqual(clean["correction"], clean["input"])
        self.assertEqual(clean["metadata"]["expected_issues"], [])
        self.assertTrue(clean["metadata"]["clean_control"])

        spelling = rows[1]
        self.assertEqual(spelling["input"], "Вся конструкция держится засчет громадного веса.")
        self.assertEqual(spelling["correction"], "Вся конструкция держится за счет громадного веса.")
        issue = spelling["metadata"]["expected_issues"][0]
        bad = "засчет"
        expected_start = len("Вся конструкция держится ".encode("utf-8"))
        self.assertEqual((issue["start"], issue["end"]), (expected_start, expected_start + len(bad.encode("utf-8"))))
        self.assertEqual(issue["replacement_any_of"], ["за счет"])
        self.assertEqual(issue["external_label"], "S:ORTH")

        multi = rows[2]
        self.assertEqual(len(multi["metadata"]["expected_issues"]), 2)
        self.assertEqual(multi["labels"], ["S:ORTH", "PUNCT"])
        self.assertNotIn(", благодаря", multi["correction"])

    def test_gera_drop_clean_removes_noop_only_blocks(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "gera-dirty.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/gera.py",
                "--input",
                "testdata/fixtures/import/gera",
                "--split",
                "dev",
                "--drop-clean",
                "--output",
                str(output),
            )
            rows = read_jsonl(output)
        self.assertEqual(len(rows), 2)
        self.assertTrue(all(row["metadata"]["expected_issues"] for row in rows))


if __name__ == "__main__":
    unittest.main()
