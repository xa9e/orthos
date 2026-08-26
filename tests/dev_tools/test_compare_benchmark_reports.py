import importlib.util
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
COMPARATOR_PATH = ROOT / "scripts/eval/compare_benchmark_reports.py"
SPEC = importlib.util.spec_from_file_location("compare_benchmark_reports", COMPARATOR_PATH)
assert SPEC is not None and SPEC.loader is not None
comparator = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = comparator
SPEC.loader.exec_module(comparator)


def by_metric(diff: dict) -> dict[str, dict]:
    return {item["metric"]: item for item in diff["comparisons"]}


class CompareBenchmarkReportsTest(unittest.TestCase):
    def test_precision_down_recall_up_is_an_explicit_tradeoff(self):
        diff = comparator.compare_reports(
            {"overall": {"precision": 0.90, "recall": 0.70}},
            {"overall": {"precision": 0.80, "recall": 0.80}},
        )
        metrics = by_metric(diff)
        self.assertEqual(metrics["precision"]["status"], "regression")
        self.assertEqual(metrics["recall"]["status"], "improvement")
        self.assertAlmostEqual(metrics["precision"]["absolute_delta"], -0.10)
        self.assertAlmostEqual(metrics["recall"]["absolute_delta"], 0.10)
        self.assertEqual(len(diff["tradeoffs"]), 1)
        self.assertEqual(diff["tradeoffs"][0]["recall_improvement"]["metric"], "recall")
        self.assertEqual(diff["tradeoffs"][0]["cost_regressions"][0]["metric"], "precision")

    def test_false_positive_metrics_are_lower_is_better_regressions(self):
        diff = comparator.compare_reports(
            {"metrics": {"fp": 2, "fpr": 0.10, "false_positive_rate": 0.10}},
            {"metrics": {"fp": 4, "fpr": 0.15, "false_positive_rate": 0.15}},
        )
        metrics = by_metric(diff)
        for name in ("fp", "fpr", "false_positive_rate"):
            self.assertEqual(metrics[name]["direction"], "lower")
            self.assertEqual(metrics[name]["status"], "regression")

    def test_missing_and_null_metrics_are_unavailable(self):
        diff = comparator.compare_reports(
            {"metrics": {"precision": None, "recall": 0.5, "accuracy": 0.9}},
            {"metrics": {"precision": 0.8, "recall": None}},
        )
        metrics = by_metric(diff)
        self.assertEqual(metrics["precision"]["availability"], "baseline_null")
        self.assertEqual(metrics["recall"]["availability"], "candidate_null")
        self.assertEqual(metrics["accuracy"]["availability"], "candidate_missing")
        self.assertTrue(all(metrics[name]["status"] == "unavailable" for name in metrics))

    def test_zero_baseline_has_safe_relative_delta(self):
        diff = comparator.compare_reports(
            {"metrics": {"fp": 0, "recall": 0}},
            {"metrics": {"fp": 1, "recall": 0}},
        )
        metrics = by_metric(diff)
        self.assertEqual(metrics["fp"]["absolute_delta"], 1.0)
        self.assertIsNone(metrics["fp"]["relative_delta"])
        self.assertEqual(metrics["fp"]["status"], "regression")
        self.assertEqual(metrics["recall"]["relative_delta"], 0.0)
        self.assertEqual(metrics["recall"]["status"], "unchanged")

    def test_composite_and_list_slices_are_discovered_without_schema_pinning(self):
        diff = comparator.compare_reports(
            {
                "source_issues_by_dataset_label": {"grammar": 2},
                "rows": [
                    {"dataset": "d1", "rule": "r1", "precision": 0.8},
                    {"dataset": "d2", "rule": "r2", "precision": 0.7},
                ],
            },
            {
                "source_issues_by_dataset_label": {"grammar": 3},
                "rows": [
                    {"rule": "r2", "dataset": "d2", "precision": 0.75},
                    {"rule": "r1", "dataset": "d1", "precision": 0.85},
                ],
            },
        )
        self.assertIn("grammar", diff["breakdown"]["label"])
        self.assertEqual(sorted(diff["breakdown"]["dataset"]), ["d1", "d2"])
        self.assertEqual(sorted(diff["breakdown"]["rule"]), ["r1", "r2"])
        list_metrics = [item for item in diff["comparisons"] if item["metric"] == "precision"]
        self.assertEqual([item["status"] for item in list_metrics], ["improvement", "improvement"])
        self.assertTrue(all(item["pointer"].startswith("/rows/") for item in list_metrics))

    def test_new_and_removed_rule_slices_are_reported(self):
        diff = comparator.compare_reports(
            {
                "by_rule": {
                    "rule.old": {"precision": 0.9},
                    "rule.keep": {"precision": 0.8},
                }
            },
            {
                "by_rule": {
                    "rule.new": {"precision": 0.95},
                    "rule.keep": {"precision": 0.8},
                }
            },
        )
        changes = diff["slice_changes"]["rule"]
        self.assertEqual(changes["added"], ["rule.new"])
        self.assertEqual(changes["removed"], ["rule.old"])
        self.assertEqual(diff["breakdown"]["rule"]["rule.new"]["slice_status"], "added")
        self.assertEqual(diff["breakdown"]["rule"]["rule.old"]["slice_status"], "removed")

    def test_ordering_is_deterministic(self):
        baseline_a = {
            "by_rule": {"z": {"precision": 0.4}, "a": {"precision": 0.7}},
            "overall": {"recall": 0.5, "precision": 0.6},
        }
        candidate_a = {
            "overall": {"precision": 0.7, "recall": 0.4},
            "by_rule": {"a": {"precision": 0.8}, "z": {"precision": 0.3}},
        }
        baseline_b = {
            "overall": {"precision": 0.6, "recall": 0.5},
            "by_rule": {"a": {"precision": 0.7}, "z": {"precision": 0.4}},
        }
        candidate_b = {
            "by_rule": {"z": {"precision": 0.3}, "a": {"precision": 0.8}},
            "overall": {"recall": 0.4, "precision": 0.7},
        }
        diff_a = comparator.compare_reports(baseline_a, candidate_a)
        diff_b = comparator.compare_reports(baseline_b, candidate_b)
        self.assertEqual(diff_a, diff_b)
        paths = [item["path"] for item in diff_a["comparisons"]]
        self.assertEqual(paths, sorted(paths))

    def test_threshold_gate_pass_and_fail_are_serialized_for_ci(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            baseline = tmp / "baseline.json"
            candidate = tmp / "candidate.json"
            passed_diff = tmp / "pass.json"
            failed_diff = tmp / "fail.json"
            baseline.write_text(json.dumps({"overall": {"precision": 0.90}}), encoding="utf-8")
            candidate.write_text(json.dumps({"overall": {"precision": 0.89}}), encoding="utf-8")

            passed = subprocess.run(
                [
                    sys.executable,
                    str(COMPARATOR_PATH),
                    str(baseline),
                    str(candidate),
                    "--json-out",
                    str(passed_diff),
                    "--max-absolute-regression",
                    "precision=0.02",
                ],
                cwd=ROOT,
                text=True,
                capture_output=True,
            )
            failed = subprocess.run(
                [
                    sys.executable,
                    str(COMPARATOR_PATH),
                    str(baseline),
                    str(candidate),
                    "--json-out",
                    str(failed_diff),
                    "--max-absolute-regression",
                    "precision=0.005",
                ],
                cwd=ROOT,
                text=True,
                capture_output=True,
            )
            passed_json = json.loads(passed_diff.read_text(encoding="utf-8"))
            failed_json = json.loads(failed_diff.read_text(encoding="utf-8"))

        self.assertEqual(passed.returncode, 0, passed.stderr)
        self.assertTrue(passed_json["gate"]["passed"])
        self.assertEqual(failed.returncode, 2, failed.stderr)
        self.assertFalse(failed_json["gate"]["passed"])
        self.assertIn("Gate: FAIL", failed.stdout)
        self.assertEqual(failed_json["gate"]["checks"][0]["reason"], "threshold_exceeded")


if __name__ == "__main__":
    unittest.main()
