from __future__ import annotations

import bz2
import csv
import tempfile
import unittest
import zipfile
from pathlib import Path

from tests.importer_tests.support import PYTHON, run_cmd

class MorphImporterSmokeTests(unittest.TestCase):
    def test_morph_fixture_converter_normalizes_opencorpora_xml(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "morph.tsv"
            run_cmd(
                PYTHON,
                "scripts/import_morph/convert_fixture.py",
                "--input",
                "testdata/fixtures/morph/opencorpora.xml",
                "--output",
                str(output),
                "--source-format",
                "opencorpora-xml",
                "--source-id",
                "fixture.opencorpora.xml",
            )
            rows = output.read_text(encoding="utf-8").splitlines()

        self.assertEqual(rows[0].split("\t"), ["form", "lemma", "pos", "features", "lemma_id", "paradigm_id", "source_id", "stress"])
        self.assertIn(
            "кота\tкот\tNOUN\tNOUN|anim|masc|gent|sing\topencorpora:1\topencorpora:paradigm:1\tfixture.opencorpora.xml\t",
            rows,
        )

    def test_streaming_opencorpora_converter_inlines_linked_lexemes(self) -> None:
        fixture = Path("testdata/fixtures/morph/opencorpora-linked.xml")
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            bz2_path = tmp / "dict.opcorpora.xml.bz2"
            bz2_path.write_bytes(bz2.compress(fixture.read_bytes()))
            zip_path = tmp / "dict.opcorpora.xml.zip"
            with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as archive:
                archive.write(fixture, "nested/dict.opcorpora.xml")

            for source in [fixture, bz2_path, zip_path]:
                output = tmp / f"{source.suffix.removeprefix('.')}linked.tsv"
                run_cmd(
                    PYTHON,
                    "scripts/import_morph/convert_opencorpora_streaming.py",
                    "--input",
                    str(source),
                    "--output",
                    str(output),
                    "--source-id",
                    "fixture.opencorpora.linked",
                )
                with output.open(encoding="utf-8", newline="") as stream:
                    rows = list(csv.DictReader(stream, delimiter="\t"))
                by_form = {row["form"]: row for row in rows}

                self.assertEqual(len(rows), 8, source)
                self.assertEqual(by_form["говорит"]["lemma"], "говорить")
                self.assertEqual(by_form["говорит"]["lemma_id"], "opencorpora:11")
                self.assertEqual(
                    by_form["говорит"]["paradigm_id"],
                    "opencorpora:paradigm:11",
                )
                self.assertEqual(by_form["говорить"]["pos"], "INFN")
                self.assertEqual(by_form["красивый"]["lemma"], "красивый")
                self.assertEqual(by_form["красивее"]["lemma"], "красивый")
                self.assertEqual(by_form["красивее"]["lemma_id"], "opencorpora:30")
                self.assertEqual(by_form["красиво"]["lemma"], "красиво")
                self.assertEqual(by_form["красиво"]["lemma_id"], "opencorpora:32")
                self.assertEqual(by_form["первый"]["lemma"], "первый")
                self.assertEqual(by_form["первый"]["lemma_id"], "opencorpora:21")

    def test_morph_fixture_converter_normalizes_pymorphy_export(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "pymorphy.tsv"
            run_cmd(
                PYTHON,
                "scripts/import_morph/convert_fixture.py",
                "--input",
                "testdata/fixtures/morph/pymorphy.tsv",
                "--output",
                str(output),
                "--source-format",
                "pymorphy-tsv",
                "--source-id",
                "fixture.pymorphy",
                "--no-header",
            )
            rows = output.read_text(encoding="utf-8").splitlines()

        self.assertEqual(len(rows), 2)
        self.assertIn("стали\tсталь\tNOUN\tNOUN|inan|femn|sing|gent", rows[0])
