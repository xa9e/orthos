from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, read_jsonl, run_cmd


class SyntErrImporterTests(unittest.TestCase):
    def test_synterr_import_preserves_external_rule_and_exact_local_byte_span(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "synterr.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/synterr.py",
                "--input",
                "testdata/fixtures/import/synterr/qwen_sft_v4.jsonl",
                "--output",
                str(output),
            )
            rows = read_jsonl(output)

        self.assertEqual(len(rows), 3)
        homogeneous = rows[0]
        self.assertEqual(homogeneous["input"], "Я знаю, что он придёт, и что встреча состоится.")
        self.assertEqual(homogeneous["correction"], "Я знаю, что он придёт и что встреча состоится.")
        issue = homogeneous["metadata"]["expected_issues"][0]
        self.assertEqual(issue["replacement_any_of"], [""])
        self.assertNotIn("rule_ids_any_of", issue)
        self.assertEqual(
            homogeneous["input"].encode("utf-8")[issue["start"] : issue["end"]].decode("utf-8"),
            ",",
        )
        self.assertEqual(homogeneous["metadata"]["orthos_rule_mapping"], [])

        spelling = rows[1]
        self.assertEqual(spelling["metadata"]["orthos_rule_mapping"], [])
        self.assertNotIn("rule_ids_any_of", spelling["metadata"]["expected_issues"][0])
        self.assertTrue(spelling["metadata"]["paired_differential"])

    def test_synterr_mapped_only_requires_explicit_audited_mapping(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            mapping = tmp / "mapping.json"
            mapping.write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "mappings": {
                            "Запятая на стыке двух союзов": ["ru.fixture.audited-junction"]
                        },
                    },
                    ensure_ascii=False,
                ),
                encoding="utf-8",
            )
            output = tmp / "synterr-mapped.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/synterr.py",
                "--input",
                "testdata/fixtures/import/synterr/qwen_sft_v4.jsonl",
                "--rule-map",
                str(mapping),
                "--mapped-only",
                "--output",
                str(output),
            )
            rows = read_jsonl(output)
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["metadata"]["synterr_rule"], "Запятая на стыке двух союзов")
        self.assertEqual(
            rows[0]["metadata"]["expected_issues"][0]["rule_ids_any_of"],
            ["ru.fixture.audited-junction"],
        )


if __name__ == "__main__":
    unittest.main()
