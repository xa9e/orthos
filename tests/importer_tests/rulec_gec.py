from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, read_jsonl, run_cmd


class RulecGecImporterTests(unittest.TestCase):
    def test_rulec_m2_import_keeps_external_labels_and_clean_controls(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "rulec.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/rulec_gec.py",
                "--input",
                "testdata/fixtures/import/rulec-gec",
                "--split",
                "dev",
                "--output",
                str(output),
            )
            rows = read_jsonl(output)
        self.assertEqual(len(rows), 2)
        dirty = rows[0]
        self.assertEqual(dirty["labels"], ["Сущ.:Падеж"])
        self.assertEqual(dirty["correction"], "Я интересуюсь русской литературой.")
        issue = dirty["metadata"]["expected_issues"][0]
        self.assertEqual(issue["external_label"], "Сущ.:Падеж")
        self.assertEqual(issue["replacement_any_of"], ["русской литературой"])
        self.assertEqual(
            dirty["input"].encode("utf-8")[issue["start"] : issue["end"]].decode("utf-8"),
            "русская литература",
        )
        clean = rows[1]
        self.assertEqual(clean["metadata"]["expected_issues"], [])
        self.assertTrue(clean["metadata"]["clean_control"])


if __name__ == "__main__":
    unittest.main()
