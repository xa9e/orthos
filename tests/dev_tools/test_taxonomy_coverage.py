import json
import tempfile
import unittest
from pathlib import Path

from scripts.eval.taxonomy_coverage import (
    build_report,
    case_polarity,
    discover_inputs,
    load_records,
    load_rule_inventory,
    load_taxonomy,
)


ROOT = Path(__file__).resolve().parents[2]
TAXONOMY = ROOT / "data/evaluation-task-taxonomy.json"


class TaxonomyCoverageTest(unittest.TestCase):
    def test_case_polarity_prefers_explicit_exact_expectations(self):
        self.assertEqual(
            case_polarity({"input": "same", "correction": "same", "metadata": {"expected_rule_ids": ["ru.x"]}}),
            "positive",
        )
        self.assertEqual(
            case_polarity({"input": "different", "correction": "fixed", "metadata": {"expected_rule_ids": []}}),
            "clean_control",
        )
        self.assertEqual(case_polarity({"input": "same", "correction": "same"}), "clean_control")

    def test_report_maps_semantics_and_counts_rule_contracts(self):
        taxonomy = load_taxonomy(TAXONOMY)
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            rules = tmp / "rules"
            rules.mkdir()
            (rules / "sample.yaml").write_text(
                """version: 1\nrules:\n- id: ru.grammar.subject_predicate_agreement_basic\n  domain: grammar\n  status: implemented\n- id: ru.style.document_style_consistency_seed\n  domain: style\n  status: implemented\n- id: ru.orthography.uncovered_demo\n  domain: orthography\n  status: implemented\n""",
                encoding="utf-8",
            )
            jsonl = tmp / "cases.jsonl"
            rows = [
                {
                    "id": "agreement-positive",
                    "dataset": "curated",
                    "input": "Они пришёл.",
                    "correction": "Они пришли.",
                    "labels": ["subject predicate agreement", "new-unmapped-label"],
                    "metadata": {"expected_rule_ids": ["ru.grammar.subject_predicate_agreement_basic"]},
                },
                {
                    "id": "agreement-control",
                    "dataset": "curated",
                    "input": "Они пришли.",
                    "correction": "Они пришли.",
                    "labels": ["false positive"],
                    "expectations": {"input_must_not_trigger": ["ru.grammar.subject_predicate_agreement_basic"]},
                },
                {
                    "id": "document-positive",
                    "dataset": "document",
                    "input": "API API",
                    "correction": "API SDK",
                    "labels": ["document context"],
                    "expectations": {"input_must_trigger": ["ru.style.document_style_consistency_seed"]},
                },
            ]
            jsonl.write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows), encoding="utf-8")
            report = build_report(load_records([jsonl]), [jsonl], taxonomy, load_rule_inventory(rules))

        self.assertEqual(report["summary"]["cases"], 3)
        self.assertEqual(report["summary"]["positive_cases"], 2)
        self.assertEqual(report["summary"]["clean_control_cases"], 1)
        self.assertEqual(report["summary"]["rules_with_evaluation_coverage"], 2)
        agreement = next(task for task in report["tasks"] if task["id"] == "agreement")
        self.assertEqual((agreement["cases"], agreement["positive_cases"], agreement["clean_control_cases"]), (2, 1, 1))
        self.assertEqual(agreement["covered_rule_count"], 1)
        document = next(task for task in report["tasks"] if task["id"] == "document_context")
        self.assertEqual(document["cases"], 1)
        self.assertIn("ru.orthography.uncovered_demo", report["rule_coverage"]["uncovered_implemented_rules"])
        self.assertEqual(report["unknown_labels"], [{"label": "new-unmapped-label", "cases": 1}])
        self.assertIn("document_context", report["gaps"]["near_empty_tasks"])
        self.assertTrue(any(item["task"] == "document_context" for item in report["tiny_slices"]))

    def test_unmapped_case_and_covered_rule_are_reported(self):
        taxonomy = load_taxonomy(TAXONOMY)
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            rules = tmp / "rules"
            rules.mkdir()
            (rules / "sample.yaml").write_text(
                """version: 1\nrules:\n- id: ru.grammar.repeated_word\n  domain: grammar\n  status: implemented\n""",
                encoding="utf-8",
            )
            jsonl = tmp / "cases.jsonl"
            jsonl.write_text(
                json.dumps(
                    {
                        "id": "unmapped",
                        "dataset": "technical",
                        "input": "слово слово",
                        "correction": "слово",
                        "labels": ["technical"],
                        "metadata": {"expected_rule_ids": ["ru.grammar.repeated_word"]},
                    },
                    ensure_ascii=False,
                )
                + "\n",
                encoding="utf-8",
            )
            report = build_report(load_records([jsonl]), [jsonl], taxonomy, load_rule_inventory(rules))

        self.assertEqual(report["summary"]["cases_without_task_family"], 1)
        self.assertEqual(report["gaps"]["cases_without_task_family"][0]["id"], "unmapped")
        self.assertEqual(report["gaps"]["covered_rules_without_task_family"], ["ru.grammar.repeated_word"])

    def test_recursive_discovery_accepts_future_fixture_files(self):
        with tempfile.TemporaryDirectory() as tmpdir:
            root = Path(tmpdir)
            nested = root / "new" / "agent-a12"
            nested.mkdir(parents=True)
            first = root / "a.jsonl"
            second = nested / "b.jsonl"
            ignored = nested / "release-gate.json"
            first.write_text("{}\n", encoding="utf-8")
            second.write_text("{}\n", encoding="utf-8")
            ignored.write_text("{}\n", encoding="utf-8")
            found = discover_inputs([], [root])
        self.assertEqual({path.name for path in found}, {"a.jsonl", "b.jsonl"})


if __name__ == "__main__":
    unittest.main()
