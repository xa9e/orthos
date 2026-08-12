from __future__ import annotations

import bz2
import json
import subprocess
import zipfile
import tempfile
import textwrap
import unittest
from pathlib import Path

from tests.importer_tests.support import (
    PYTHON,
    ROOT,
    make_zip_from_dir,
    read_jsonl,
    run_cmd,
)

class ImporterSmokeTests(unittest.TestCase):
    def test_opencorpora_clean_importer_streams_plain_bz2_and_zip_exports(self) -> None:
        fixture = ROOT / "testdata/fixtures/import/opencorpora-annotated.xml"
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            bz2_path = tmp / "annot.opcorpora.xml.bz2"
            bz2_path.write_bytes(bz2.compress(fixture.read_bytes()))
            zip_path = tmp / "annot.opcorpora.xml.zip"
            with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as archive:
                archive.write(fixture, "nested/annot.opcorpora.xml")

            for source in [fixture, bz2_path, zip_path]:
                output = tmp / f"{source.suffix.removeprefix('.')}clean.jsonl"
                run_cmd(
                    PYTHON,
                    "scripts/import/opencorpora_annotated.py",
                    "--input",
                    str(source),
                    "--output",
                    str(output),
                )
                records = read_jsonl(output)
                self.assertEqual(len(records), 2, source)
                self.assertEqual(records[0]["input"], "Врач пришла.")
                self.assertEqual(records[0]["correction"], records[0]["input"])
                self.assertEqual(records[0]["labels"], ["clean", "opencorpora"])
                self.assertTrue(records[0]["metadata"]["clean_corpus"])
                self.assertEqual(records[1]["input"], "Он спросил: «что делать дальше?»")

    def test_rlc_importer_uses_common_schema_and_groups_rlc_test(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "rlc.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/rlc_annotated.py",
                "--input",
                "testdata/fixtures/import/rlc-annotated",
                "--output",
                str(output),
                "--part",
                "all",
            )
            records = read_jsonl(output)
        self.assertEqual(len(records), 2)
        self.assertEqual(records[0]["dataset"], "rlc-annotated")
        self.assertEqual(records[0]["input"], "Я незнаю ответ.")
        self.assertEqual(records[0]["correction"], "Я не знаю ответ.")
        self.assertEqual(records[0]["labels"], ["ortho"])
        self.assertEqual(len(records[1]["edits"]), 2)

    def test_lorugec_xlsx_importer_preserves_rule_metadata(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "lorugec.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/lorugec.py",
                "--input",
                "testdata/fixtures/import/lorugec",
                "--output",
                str(output),
            )
            records = read_jsonl(output)
        self.assertEqual(len(records), 2)
        self.assertEqual(records[0]["dataset"], "lorugec")
        self.assertEqual(records[0]["input"], "Я знаю что он придёт.")
        self.assertEqual(records[0]["correction"], "Я знаю, что он придёт.")
        self.assertEqual(records[0]["metadata"]["subset"], "test")
        self.assertIn("Punctuation", records[0]["labels"])
        self.assertEqual(records[1]["metadata"]["subset"], "validation")

    def test_lorugec_m2_fallback_importer(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "lorugec-m2.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/lorugec.py",
                "--input",
                "testdata/fixtures/import/lorugec",
                "--source",
                "m2",
                "--output",
                str(output),
            )
            records = read_jsonl(output)
        self.assertEqual(len(records), 2)
        self.assertEqual(records[0]["input"], "Я незнаю ответ.")
        self.assertEqual(records[0]["correction"], "Я не знаю ответ.")
        self.assertEqual(records[1]["correction"], "Я знаю, что он придёт.")

    def test_ruspellgold_importer_can_keep_or_skip_identical_pairs(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "ruspellgold.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/ruspellgold.py",
                "--input",
                "testdata/fixtures/import/ruspellgold",
                "--output",
                str(output),
            )
            records = read_jsonl(output)
        self.assertEqual(len(records), 1)
        self.assertEqual(records[0]["labels"], ["spelling"])
        self.assertEqual(records[0]["metadata"]["domain"], "news")


    def test_dataset_specific_importers_accept_zip_archives(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)

            rlc_zip = make_zip_from_dir(ROOT / "testdata/fixtures/import/rlc-annotated", tmp / "rlc-annotated-main.zip", "rlc-annotated-main")
            rlc_output = tmp / "rlc.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/rlc_annotated.py",
                "--input",
                str(rlc_zip),
                "--output",
                str(rlc_output),
                "--part",
                "all",
            )
            self.assertEqual(len(read_jsonl(rlc_output)), 2)

            lorugec_zip = make_zip_from_dir(ROOT / "testdata/fixtures/import/lorugec", tmp / "LORuGEC-main.zip", "LORuGEC-main")
            lorugec_output = tmp / "lorugec.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/lorugec.py",
                "--input",
                str(lorugec_zip),
                "--output",
                str(lorugec_output),
            )
            self.assertEqual(len(read_jsonl(lorugec_output)), 2)

            ruspellgold_zip = make_zip_from_dir(ROOT / "testdata/fixtures/import/ruspellgold", tmp / "RuSpellGold.zip", "RuSpellGold")
            ruspellgold_output = tmp / "ruspellgold.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/ruspellgold.py",
                "--input",
                str(ruspellgold_zip),
                "--output",
                str(ruspellgold_output),
            )
            self.assertEqual(len(read_jsonl(ruspellgold_output)), 1)
