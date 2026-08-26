from __future__ import annotations

import json
import runpy
import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, ROOT, run_cmd

BENCHMARK = runpy.run_path(
    str(ROOT / "scripts/eval/benchmark_jsonl.py"),
    run_name="benchmark_jsonl_confusion_test",
)
binary_confusion_metrics = BENCHMARK["binary_confusion_metrics"]
record_detection_report = BENCHMARK["record_detection_report"]
exact_rule_expectation_report = BENCHMARK["exact_rule_expectation_report"]
occurrence_expectation_evaluation = BENCHMARK["occurrence_expectation_evaluation"]
CheckResult = BENCHMARK["CheckResult"]


def result(*rule_ids: str, issues: tuple[dict, ...] | None = None):
    if issues is None:
        issues = tuple({"rule_id": rule_id} for rule_id in rule_ids)
    return CheckResult(issue_count=len(issues), rule_ids=tuple(rule_ids), issues=issues)


class ConfusionMetricTests(unittest.TestCase):
    def test_zero_tp_fp_fn_tn_cases(self) -> None:
        cases = {
            "zero_tp": (
                (0, 1, 1, 1),
                {"precision": 0.0, "recall": 0.0, "specificity": 0.5, "f1": 0.0, "accuracy": 1 / 3, "mcc": -0.5},
            ),
            "zero_fp": (
                (1, 0, 1, 1),
                {"precision": 1.0, "recall": 0.5, "specificity": 1.0, "fpr": 0.0, "accuracy": 2 / 3, "mcc": 0.5},
            ),
            "zero_fn": (
                (1, 1, 0, 1),
                {"precision": 0.5, "recall": 1.0, "fnr": 0.0, "specificity": 0.5, "accuracy": 2 / 3, "mcc": 0.5},
            ),
            "zero_tn": (
                (1, 1, 1, 0),
                {"precision": 0.5, "recall": 0.5, "specificity": 0.0, "fpr": 1.0, "accuracy": 1 / 3, "mcc": -0.5},
            ),
        }
        for name, (counts, expected) in cases.items():
            with self.subTest(name=name):
                metrics = binary_confusion_metrics(*counts)
                for key, value in expected.items():
                    self.assertAlmostEqual(metrics[key], value, places=6)

    def test_positive_only_denominators(self) -> None:
        metrics = binary_confusion_metrics(tp=2, fp=0, fn=1, tn=0)
        self.assertEqual(metrics["precision"], 1.0)
        self.assertAlmostEqual(metrics["recall"], 2 / 3, places=6)
        self.assertAlmostEqual(metrics["fnr"], 1 / 3, places=6)
        self.assertIsNone(metrics["specificity"])
        self.assertIsNone(metrics["fpr"])
        self.assertIsNone(metrics["balanced_accuracy"])
        self.assertAlmostEqual(metrics["accuracy"], 2 / 3, places=6)
        self.assertIsNone(metrics["mcc"])

    def test_negative_only_denominators(self) -> None:
        metrics = binary_confusion_metrics(tp=0, fp=1, fn=0, tn=2)
        self.assertEqual(metrics["precision"], 0.0)
        self.assertIsNone(metrics["recall"])
        self.assertIsNone(metrics["sensitivity"])
        self.assertAlmostEqual(metrics["specificity"], 2 / 3, places=6)
        self.assertAlmostEqual(metrics["fpr"], 1 / 3, places=6)
        self.assertIsNone(metrics["fnr"])
        self.assertIsNone(metrics["f1"])
        self.assertIsNone(metrics["f0_5"])
        self.assertIsNone(metrics["balanced_accuracy"])
        self.assertAlmostEqual(metrics["accuracy"], 2 / 3, places=6)
        self.assertIsNone(metrics["mcc"])

    def test_empty_confusion_is_all_undefined_rates(self) -> None:
        metrics = binary_confusion_metrics(tp=0, fp=0, fn=0, tn=0)
        for key in (
            "precision", "recall", "sensitivity", "specificity", "fpr",
            "fnr", "f1", "f0_5", "balanced_accuracy", "accuracy", "mcc",
        ):
            self.assertIsNone(metrics[key], key)

    def test_record_detection_positive_negative_empty_and_no_diagnostics(self) -> None:
        positive_records = [
            {"input": "bad 1", "correction": "good 1"},
            {"input": "bad 2", "targets": ["good 2"]},
        ]
        positive = record_detection_report(
            positive_records, ["good 1", "good 2"], [result("r"), result()]
        )
        self.assertEqual((positive["tp"], positive["fp"], positive["fn"], positive["tn"]), (1, 0, 1, 0))
        self.assertIsNone(positive["specificity"])

        negative_records = [
            {"input": "clean 1", "correction": "clean 1"},
            {"input": "clean 2", "targets": ["clean 2"]},
        ]
        negative = record_detection_report(
            negative_records, ["clean 1", "clean 2"], [result("noise"), result()]
        )
        self.assertEqual((negative["tp"], negative["fp"], negative["fn"], negative["tn"]), (0, 1, 0, 1))
        self.assertIsNone(negative["recall"])

        empty = record_detection_report([], [], [])
        self.assertEqual(empty["evaluated_records"], 0)
        self.assertIsNone(empty["accuracy"])

        mixed_no_diagnostics = record_detection_report(
            [
                {"input": "bad", "correction": "good"},
                {"input": "clean", "correction": "clean"},
                {"input": "unlabeled"},
            ],
            ["good", "clean", ""],
            [result(), result(), result()],
        )
        self.assertEqual(
            (
                mixed_no_diagnostics["tp"],
                mixed_no_diagnostics["fp"],
                mixed_no_diagnostics["fn"],
                mixed_no_diagnostics["tn"],
            ),
            (0, 0, 1, 1),
        )
        self.assertEqual(mixed_no_diagnostics["excluded_records_without_reference"], 1)
        self.assertIsNone(mixed_no_diagnostics["precision"])
        self.assertEqual(mixed_no_diagnostics["recall"], 0.0)
        self.assertEqual(mixed_no_diagnostics["specificity"], 1.0)
        self.assertIsNone(mixed_no_diagnostics["f1"])
        self.assertEqual(mixed_no_diagnostics["balanced_accuracy"], 0.5)
        self.assertEqual(mixed_no_diagnostics["accuracy"], 0.5)
        self.assertIsNone(mixed_no_diagnostics["mcc"])

    def test_json_report_exposes_record_confusion_without_removing_legacy_proxies(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dataset = tmp / "records.jsonl"
            pairs = [
                ("dirty-hit", "bad-hit", "good-hit"),
                ("dirty-miss", "bad-miss", "good-miss"),
                ("clean-fp", "clean-fp", "clean-fp"),
                ("clean-tn", "clean-tn", "clean-tn"),
            ]
            records = [
                {
                    "id": record_id,
                    "dataset": "fixture",
                    "source_file": "fixture",
                    "input": input_text,
                    "correction": correction,
                    "targets": [correction],
                    "edits": [],
                    "labels": [],
                    "metadata": {},
                }
                for record_id, input_text, correction in pairs
            ]
            dataset.write_text(
                "".join(json.dumps(record) + "\n" for record in records),
                encoding="utf-8",
            )
            checker = tmp / "checker.py"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json, pathlib, sys\n"
                "text = pathlib.Path(sys.argv[2]).read_text(encoding='utf-8')\n"
                "issues = [{'rule_id': 'rule.fixture'}] if text in {'bad-hit', 'clean-fp'} else []\n"
                "print(json.dumps(issues))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            output = tmp / "report.json"
            run_cmd(
                PYTHON,
                "scripts/eval/benchmark_jsonl.py",
                "--input",
                str(dataset),
                "--checker-bin",
                str(checker),
                "--mode",
                "per-record",
                "--output",
                str(output),
            )
            payload = json.loads(output.read_text(encoding="utf-8"))

        record = payload["source_record_detection"]
        self.assertEqual((record["tp"], record["fp"], record["fn"], record["tn"]), (1, 1, 1, 1))
        self.assertEqual(record["precision"], 0.5)
        self.assertEqual(record["recall"], 0.5)
        self.assertEqual(record["specificity"], 0.5)
        self.assertEqual(record["fpr"], 0.5)
        self.assertEqual(record["fnr"], 0.5)
        self.assertEqual(record["f1"], 0.5)
        self.assertEqual(record["f0_5"], 0.5)
        self.assertEqual(record["balanced_accuracy"], 0.5)
        self.assertEqual(record["accuracy"], 0.5)
        self.assertEqual(record["mcc"], 0.0)
        self.assertIn("source_detection_precision_proxy", payload)
        self.assertIn("source_detection_recall_proxy", payload)
        self.assertIn("source_detection_f0_5_proxy", payload)

    def test_exact_rule_overall_has_no_tn_but_per_rule_does(self) -> None:
        records = [
            {"id": "hit", "input": "a", "metadata": {"expected_rule_ids": ["rule.expected"]}},
            {"id": "miss", "input": "b", "metadata": {"expected_rule_ids": ["rule.expected"]}},
            {"id": "noise", "input": "c", "metadata": {"expected_rule_ids": []}},
        ]
        exact = exact_rule_expectation_report(
            records, [result("rule.expected"), result(), result("rule.unexpected")]
        )
        assert exact is not None
        self.assertEqual((exact["tp"], exact["fp"], exact["fn"], exact["tn"]), (1, 1, 1, None))
        self.assertEqual(exact["precision"], 0.5)
        self.assertEqual(exact["recall"], 0.5)
        self.assertEqual(exact["f1"], 0.5)
        self.assertIsNone(exact["specificity"])
        self.assertIsNone(exact["accuracy"])
        self.assertIsNone(exact["mcc"])

        expected_rule = exact["by_rule"]["rule.expected"]
        self.assertEqual(
            (expected_rule["tp"], expected_rule["fp"], expected_rule["fn"], expected_rule["tn"]),
            (1, 0, 1, 1),
        )
        self.assertEqual(expected_rule["specificity"], 1.0)
        self.assertAlmostEqual(expected_rule["accuracy"], 2 / 3, places=6)
        self.assertEqual(expected_rule["mcc"], 0.5)

        unexpected_rule = exact["by_rule"]["rule.unexpected"]
        self.assertEqual(
            (unexpected_rule["tp"], unexpected_rule["fp"], unexpected_rule["fn"], unexpected_rule["tn"]),
            (0, 1, 0, 2),
        )
        self.assertIsNone(unexpected_rule["recall"])
        self.assertAlmostEqual(unexpected_rule["specificity"], 2 / 3, places=6)
        self.assertAlmostEqual(unexpected_rule["accuracy"], 2 / 3, places=6)
        self.assertIsNone(unexpected_rule["mcc"])

    def test_occurrence_metrics_do_not_invent_negative_spans(self) -> None:
        records = [
            {
                "id": "tp",
                "input": "bad",
                "metadata": {
                    "expected_issues": [
                        {"start": 0, "end": 3, "rule_ids_any_of": ["rule.x"]}
                    ]
                },
            },
            {
                "id": "fn",
                "input": "miss",
                "metadata": {
                    "expected_issues": [
                        {"start": 0, "end": 4, "rule_ids_any_of": ["rule.x"]}
                    ]
                },
            },
            {"id": "fp", "input": "clean", "metadata": {"expected_issues": []}},
        ]
        tp_issue = {"rule_id": "rule.x", "span": {"start": 0, "end": 3}}
        fp_issue = {"rule_id": "rule.noise", "span": {"start": 0, "end": 5}}
        occurrence, _ = occurrence_expectation_evaluation(
            records,
            [
                result("rule.x", issues=(tp_issue,)),
                result(),
                result("rule.noise", issues=(fp_issue,)),
            ],
        )
        assert occurrence is not None
        self.assertEqual((occurrence["tp"], occurrence["fp"], occurrence["fn"], occurrence["tn"]), (1, 1, 1, None))
        self.assertEqual(occurrence["precision"], 0.5)
        self.assertEqual(occurrence["recall"], 0.5)
        self.assertEqual(occurrence["fnr"], 0.5)
        self.assertEqual(occurrence["f1"], 0.5)
        self.assertEqual(occurrence["f0_5"], 0.5)
        self.assertIsNone(occurrence["specificity"])
        self.assertIsNone(occurrence["fpr"])
        self.assertIsNone(occurrence["balanced_accuracy"])
        self.assertIsNone(occurrence["accuracy"])
        self.assertIsNone(occurrence["mcc"])
        self.assertIsNone(occurrence["location_tn"])
        self.assertIsNone(occurrence["by_rule"]["rule.x"]["tn"])


if __name__ == "__main__":
    unittest.main()
