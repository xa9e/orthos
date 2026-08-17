import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
BENCHMARK = ROOT / "scripts/eval/benchmark_jsonl.py"

class BenchmarkGateTest(unittest.TestCase):
    def make_checker(self, tmp: Path) -> Path:
        checker = tmp / "checker.py"
        checker.write_text(
            "#!/usr/bin/env python3\n"
            "import json, sys\n"
            "text = open(sys.argv[2], encoding='utf-8').read()\n"
            "issues = []\n"
            "if 'bad-hit' in text or 'good-fp' in text:\n"
            "    issues.append({'rule_id': 'ru.grammar.test_gate', 'start': {'line': 1, 'column': 1}, "
            "'end': {'line': 1, 'column': 2}, 'excerpt': text[:20]})\n"
            "print(json.dumps(issues, ensure_ascii=False))\n",
            encoding="utf-8",
        )
        checker.chmod(0o755)
        return checker

    def write_records(self, path: Path, rows: list[tuple[str, str]]) -> None:
        records = [
            {
                "id": f"gate/{index}",
                "dataset": "gate-fixture",
                "source_file": "fixture.txt",
                "input": source,
                "correction": target,
                "targets": [target],
                "labels": ["grammar"],
                "edits": [],
                "metadata": {
                    "expected_rule_ids": ["ru.grammar.test_gate"] if source != target else []
                },
            }
            for index, (source, target) in enumerate(rows, 1)
        ]
        path.write_text(
            "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in records),
            encoding="utf-8",
        )

    def run_gate(self, tmp: Path, rows: list[tuple[str, str]], *gate_args: str) -> tuple[subprocess.CompletedProcess[str], dict]:
        fixture = tmp / "fixture.jsonl"
        report = tmp / "report.json"
        checker = self.make_checker(tmp)
        self.write_records(fixture, rows)
        proc = subprocess.run(
            [
                sys.executable,
                str(BENCHMARK),
                "--input",
                str(fixture),
                "--checker-bin",
                str(checker),
                "--output",
                str(report),
                *gate_args,
            ],
            cwd=ROOT,
            text=True,
            capture_output=True,
        )
        return proc, json.loads(report.read_text(encoding="utf-8"))

    def test_threshold_gate_passes_and_is_serialized(self):
        with TemporaryDirectory() as tmpdir:
            proc, report = self.run_gate(
                Path(tmpdir),
                [("bad-hit text", "good text")],
                "--gate-min-examples",
                "1",
                "--gate-min-dirty-examples",
                "1",
                "--gate-min-recall-proxy",
                "1",
                "--gate-min-precision-proxy",
                "1",
                "--gate-min-f0-5-proxy",
                "1",
                "--gate-max-fp-diagnostics-per-1000-target-tokens",
                "0",
                "--gate-max-fp-target-sentence-rate",
                "0",
            )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertTrue(report["gate"]["enabled"])
        self.assertTrue(report["gate"]["passed"])
        self.assertEqual(len(report["gate"]["checks"]), 7)
        self.assertIn("release gate: passed", proc.stdout)

    def test_threshold_gate_fails_with_actionable_metric(self):
        with TemporaryDirectory() as tmpdir:
            proc, report = self.run_gate(
                Path(tmpdir),
                [("bad-hit text", "good text"), ("bad-miss text", "good text")],
                "--gate-min-recall-proxy",
                "0.8",
            )
        self.assertEqual(proc.returncode, 2)
        self.assertFalse(report["gate"]["passed"])
        self.assertIn("source_detection_recall_proxy=0.5", proc.stderr)
        self.assertIn("Benchmark gate failed", proc.stderr)

    def test_threshold_gate_fails_closed_when_metric_is_unavailable(self):
        with TemporaryDirectory() as tmpdir:
            proc, report = self.run_gate(
                Path(tmpdir),
                [("clean text", "clean text")],
                "--gate-min-recall-proxy",
                "0.1",
            )
        self.assertEqual(proc.returncode, 2)
        self.assertIsNone(report["source_detection_recall_proxy"])
        self.assertIn("unavailable", report["gate"]["failures"][0])

    def test_false_positive_ceiling_can_fail_the_gate(self):
        with TemporaryDirectory() as tmpdir:
            proc, report = self.run_gate(
                Path(tmpdir),
                [("bad-hit text", "good-fp text")],
                "--gate-max-fp-target-sentence-rate",
                "0",
            )
        self.assertEqual(proc.returncode, 2)
        self.assertEqual(report["false_positive_target_sentence_rate"], 1.0)
        self.assertIn("does not satisfy <= 0.0", proc.stderr)

    def test_versioned_gate_config_pins_dataset_profile_mode_and_thresholds(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fixture = tmp / "fixture.jsonl"
            report = tmp / "report.json"
            checker = self.make_checker(tmp)
            self.write_records(fixture, [("bad-hit text", "good text")])
            digest = hashlib.sha256(fixture.read_bytes()).hexdigest()
            config = tmp / "gate.json"
            config.write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "dataset_sha256": digest,
                        "expected_profile": "default",
                        "expected_mode": "per-record",
                        "expected_isolated_protocol": "jsonl",
                        "enforce_exact_expectations": True,
                        "exact_domains": {
                            "grammar": {
                                "min_expected_rule_occurrences": 1,
                                "min_precision": 1.0,
                                "min_recall": 1.0,
                                "min_f0_5": 1.0,
                            }
                        },
                        "min_examples": 1,
                        "min_dirty_examples": 1,
                        "min_recall_proxy": 1.0,
                        "min_precision_proxy": 1.0,
                        "max_fp_target_sentence_rate": 0.0,
                    }
                ),
                encoding="utf-8",
            )
            proc = subprocess.run(
                [
                    sys.executable,
                    str(BENCHMARK),
                    "--input",
                    str(fixture),
                    "--checker-bin",
                    str(checker),
                    "--gate-config",
                    str(config),
                    "--output",
                    str(report),
                ],
                cwd=ROOT,
                text=True,
                capture_output=True,
            )
            payload = json.loads(report.read_text(encoding="utf-8"))
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertTrue(payload["gate"]["passed"])
        self.assertEqual(payload["gate"]["config_path"], str(config))
        pinned = {item["metric"] for item in payload["gate"]["checks"]}
        self.assertTrue(
            {"dataset_sha256", "profile", "mode", "isolated_protocol"}.issubset(pinned)
        )
        self.assertIn("exact_domain.grammar.rule_precision", pinned)
        self.assertTrue(payload["gate"]["exact_expectations_enforced"])

    def test_gate_config_detects_dataset_drift_and_cli_threshold_overrides_config(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fixture = tmp / "fixture.jsonl"
            report = tmp / "report.json"
            checker = self.make_checker(tmp)
            self.write_records(
                fixture,
                [("bad-hit text", "good text"), ("bad-miss text", "good text")],
            )
            config = tmp / "gate.json"
            config.write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "dataset_sha256": "0" * 64,
                        "min_recall_proxy": 0.1,
                    }
                ),
                encoding="utf-8",
            )
            proc = subprocess.run(
                [
                    sys.executable,
                    str(BENCHMARK),
                    "--input",
                    str(fixture),
                    "--checker-bin",
                    str(checker),
                    "--gate-config",
                    str(config),
                    "--gate-min-recall-proxy",
                    "0.8",
                    "--output",
                    str(report),
                ],
                cwd=ROOT,
                text=True,
                capture_output=True,
            )
            payload = json.loads(report.read_text(encoding="utf-8"))
        self.assertEqual(proc.returncode, 2)
        failures = "\n".join(payload["gate"]["failures"])
        self.assertIn("dataset_sha256=", failures)
        self.assertIn("source_detection_recall_proxy=0.5", failures)
        recall = next(
            check for check in payload["gate"]["checks"]
            if check["metric"] == "source_detection_recall_proxy"
        )
        self.assertEqual(recall["threshold"], 0.8)
    def test_gate_config_rejects_unknown_keys_before_running_checker(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fixture = tmp / "fixture.jsonl"
            checker = self.make_checker(tmp)
            self.write_records(fixture, [("clean text", "clean text")])
            config = tmp / "gate.json"
            config.write_text(
                json.dumps({"schema_version": 1, "typo_threshold": 1}),
                encoding="utf-8",
            )
            proc = subprocess.run(
                [
                    sys.executable,
                    str(BENCHMARK),
                    "--input",
                    str(fixture),
                    "--checker-bin",
                    str(checker),
                    "--gate-config",
                    str(config),
                ],
                cwd=ROOT,
                text=True,
                capture_output=True,
            )
        self.assertEqual(proc.returncode, 1)
        self.assertIn("unknown benchmark gate config keys", proc.stderr)
        self.assertNotIn("Evaluation report", proc.stdout)
    def test_invalid_probability_threshold_is_rejected_by_argparse(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fixture = tmp / "fixture.jsonl"
            self.write_records(fixture, [("clean text", "clean text")])
            proc = subprocess.run(
                [
                    sys.executable,
                    str(BENCHMARK),
                    "--input",
                    str(fixture),
                    "--gate-min-recall-proxy",
                    "1.1",
                ],
                cwd=ROOT,
                text=True,
                capture_output=True,
            )
        self.assertEqual(proc.returncode, 2)
        self.assertIn("expected a number in [0, 1]", proc.stderr)
if __name__ == "__main__":
    unittest.main()
