from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, read_jsonl, run_cmd


class RuBLiMPImporterTests(unittest.TestCase):
    def test_rublimp_import_orients_pair_and_maps_direct_rule_counterpart(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "rublimp.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/rublimp.py",
                "--input",
                "testdata/fixtures/import/rublimp",
                "--output",
                str(output),
            )
            rows = read_jsonl(output)

        self.assertEqual(len(rows), 4)
        government = next(row for row in rows if row["metadata"]["subtype"] == "adp_government_case")
        self.assertEqual(government["input"], "Для человеком не такие дома строят.")
        self.assertEqual(government["correction"], "Для человека не такие дома строят.")
        issue = government["metadata"]["expected_issues"][0]
        expected_start = len("Для ".encode("utf-8"))
        self.assertEqual(issue["start"], expected_start)
        self.assertEqual(issue["end"], expected_start + len("человеком".encode("utf-8")))
        self.assertEqual(issue["replacement_any_of"], ["человека"])
        self.assertIn("ru.grammar.preposition_government_basic", issue["rule_ids_any_of"])
        self.assertTrue(government["metadata"]["paired_differential"])

        aspect = next(row for row in rows if row["metadata"]["subtype"] == "change_duration_aspect")
        self.assertEqual(aspect["metadata"]["orthos_rule_mapping"], [])
        self.assertNotIn("rule_ids_any_of", aspect["metadata"]["expected_issues"][0])

        unobservable = next(
            row for row in rows if row["id"] == "rublimp/noun_subj_predicate_agreement_gender-101"
        )
        self.assertEqual(unobservable["metadata"]["orthos_rule_mapping"], [])
        self.assertEqual(
            unobservable["metadata"]["orthos_mapping_suppression"],
            "first_or_second_person_gender_not_observable_from_sentence",
        )
        self.assertNotIn("rule_ids_any_of", unobservable["metadata"]["expected_issues"][0])

        observable = next(
            row for row in rows if row["id"] == "rublimp/noun_subj_predicate_agreement_gender-102"
        )
        self.assertEqual(
            observable["metadata"]["orthos_rule_mapping"],
            ["ru.grammar.subject_predicate_agreement_basic"],
        )
        self.assertEqual(observable["metadata"]["orthos_mapping_suppression"], "")

    def test_rublimp_mapped_only_and_per_subtype_limit(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            output = Path(tmpdir) / "rublimp-mapped.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/rublimp.py",
                "--input",
                "testdata/fixtures/import/rublimp",
                "--mapped-only",
                "--limit-per-subtype",
                "1",
                "--output",
                str(output),
            )
            rows = read_jsonl(output)
        self.assertEqual(len(rows), 2)
        self.assertEqual(
            {row["metadata"]["subtype"] for row in rows},
            {"adp_government_case", "noun_subj_predicate_agreement_gender"},
        )


if __name__ == "__main__":
    unittest.main()
