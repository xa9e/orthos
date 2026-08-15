from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, run_cmd


class TechnicalErrorInjectionTests(unittest.TestCase):
    def test_generates_single_rule_errors_only_from_explicit_clean_controls(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            clean = tmp / "clean.jsonl"
            dirty = tmp / "dirty.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/technical_prose.py",
                "--input",
                "testdata/fixtures/import/technical-prose",
                "--output",
                str(clean),
            )
            run_cmd(
                PYTHON,
                "scripts/eval/inject_technical_errors.py",
                "--input",
                str(clean),
                "--output",
                str(dirty),
                "--max-variants-per-record",
                "3",
            )
            records = [json.loads(line) for line in dirty.read_text(encoding="utf-8").splitlines()]

        self.assertGreaterEqual(len(records), 2)
        for record in records:
            self.assertNotEqual(record["input"], record["correction"])
            self.assertEqual(len(record["metadata"]["expected_rule_ids"]), 1)
            self.assertIn("injected_error", record["metadata"])
            self.assertIn("injected_from_record_id", record["metadata"])
            self.assertIn("technical-error", record["labels"])
            self.assertNotIn("clean-reference", record["labels"])

    def test_skips_records_without_explicit_clean_reference_contract(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            source = tmp / "input.jsonl"
            output = tmp / "out.jsonl"
            record = {
                "id": "unsafe/1",
                "dataset": "unsafe",
                "source_file": "fixture",
                "input": "Сервис работает нормально.",
                "correction": "Сервис работает нормально.",
                "targets": ["Сервис работает нормально."],
                "edits": [],
                "labels": ["technical"],
                "metadata": {"expected_rule_ids": []},
            }
            source.write_text(json.dumps(record, ensure_ascii=False) + "\n", encoding="utf-8")
            with self.assertRaises(Exception):
                run_cmd(
                    PYTHON,
                    "scripts/eval/inject_technical_errors.py",
                    "--input",
                    str(source),
                    "--output",
                    str(output),
                )
