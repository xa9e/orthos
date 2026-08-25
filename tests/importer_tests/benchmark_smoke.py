from __future__ import annotations

import json
import tempfile
import textwrap
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, ROOT, run_cmd


class ImporterBenchmarkSmokeTests(unittest.TestCase):
    def test_benchmark_script_accepts_fake_checker_binary(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            jsonl = tmp / "dataset.jsonl"
            run_cmd(
                PYTHON,
                "scripts/import/rlc_annotated.py",
                "--input",
                "testdata/fixtures/import/rlc-annotated",
                "--output",
                str(jsonl),
            )
            fake_checker = tmp / "fake_checker.py"
            fake_checker.write_text(
                textwrap.dedent(
                    """
                    #!/usr/bin/env python3
                    import json, pathlib, sys
                    path = pathlib.Path(sys.argv[2])
                    issues = []
                    for line_no, line in enumerate(path.read_text(encoding='utf-8').splitlines(), start=1):
                        if 'незнаю' in line:
                            issues.append({
                                'rule_id': 'ru.orthography.ne_common_confusables',
                                'start': {'line': line_no, 'column': 1},
                                'end': {'line': line_no, 'column': 7},
                                'span': {'start': 0, 'end': 6},
                                'excerpt': 'незнаю',
                                'replacement': 'не знаю',
                                'proof': {
                                    'kind': 'fixture_conflict',
                                    'confidence': 'strong',
                                    'facts': [
                                        {'key': 'left_token', 'value': 'незнаю'},
                                    ],
                                    'conflict': {'kind': 'Spacing'},
                                },
                            })
                    print(json.dumps(issues, ensure_ascii=False))
                    """
                ).strip()
                + "\n",
                encoding="utf-8",
            )
            fake_checker.chmod(0o755)
            report = tmp / "report.json"
            run_cmd(
                PYTHON,
                "scripts/eval/benchmark_jsonl.py",
                "--input",
                str(jsonl),
                "--checker-bin",
                str(fake_checker),
                "--mode",
                "per-record",
                "--output",
                str(report),
            )
            payload = json.loads(report.read_text(encoding="utf-8"))
        self.assertEqual(payload["examples"], 1)
        self.assertEqual(payload["source_diagnostics"], 1)
        self.assertEqual(payload["target_diagnostics"], 0)
        self.assertEqual(payload["target_rule_hit_rate"], 1.0)
        self.assertEqual(payload["source_detection_precision_proxy"], 1.0)
        self.assertEqual(payload["source_detection_recall_proxy"], 1.0)
        self.assertEqual(payload["source_detection_f0_5_proxy"], 1.0)
        self.assertEqual(payload["false_positive_diagnostics_per_1000_target_tokens"], 0.0)
        self.assertEqual(payload["source_issues_by_dataset_label"], {"ortho": 1})
        self.assertEqual(payload["source_issues_by_rule_id"], {"ru.orthography.ne_common_confusables": 1})
        source_examples = payload["source_diagnostic_examples_by_rule_id"]
        self.assertEqual(list(source_examples), ["ru.orthography.ne_common_confusables"])
        self.assertEqual(
            source_examples["ru.orthography.ne_common_confusables"][0]["id"],
            "rlc-annotated/sentence-1001",
        )
        issue = source_examples["ru.orthography.ne_common_confusables"][0]["issues"][0]
        self.assertEqual(issue["replacement"], "не знаю")
        self.assertEqual(issue["proof"]["conflict"], {"kind": "Spacing"})
        self.assertEqual(issue["proof"]["facts"][0]["value"], "незнаю")
        self.assertEqual(payload["target_diagnostic_examples_by_rule_id"], {})
        self.assertEqual(payload["configuration"]["examples_per_rule"], 5)
        self.assertGreaterEqual(payload["runtime"]["checker_invocations"], 2)
        self.assertEqual(payload["configuration"]["profile"], "default")
        self.assertIn("--profile", payload["configuration"]["checker_sample_command"])
        self.assertEqual(payload["unexpected_target_diagnostic_examples"], [])

    def test_benchmark_batch_size_bounds_checker_invocation_input(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            jsonl = tmp / "clean.jsonl"
            records = []
            for index in range(5):
                text = f"Чистое предложение номер {index}."
                records.append(
                    {
                        "id": f"clean/{index}",
                        "dataset": "clean",
                        "source_file": "fixture",
                        "input": text,
                        "correction": text,
                        "targets": [text],
                        "edits": [],
                        "labels": ["clean"],
                        "metadata": {},
                    }
                )
            jsonl.write_text(
                "".join(json.dumps(record, ensure_ascii=False) + "\n" for record in records),
                encoding="utf-8",
            )
            calls = tmp / "calls.txt"
            fake_checker = tmp / "fake_checker.py"
            fake_checker.write_text(
                "#!/usr/bin/env python3\n"
                "from pathlib import Path\n"
                f"Path({str(calls)!r}).open('a', encoding='utf-8').write('call\\n')\n"
                "print('[]')\n",
                encoding="utf-8",
            )
            fake_checker.chmod(0o755)
            report = tmp / "report.json"
            run_cmd(
                PYTHON,
                "scripts/eval/benchmark_jsonl.py",
                "--input",
                str(jsonl),
                "--checker-bin",
                str(fake_checker),
                "--mode",
                "batch",
                "--batch-size",
                "2",
                "--output",
                str(report),
            )
            payload = json.loads(report.read_text(encoding="utf-8"))
            call_lines = calls.read_text(encoding="utf-8").splitlines()

        self.assertEqual(payload["configuration"]["batch_size"], 2)
        self.assertTrue(payload["configuration"]["reused_identical_targets"])
        self.assertEqual(payload["runtime"]["checker_invocations"], 3)
        self.assertEqual(call_lines, ["call"] * 3)

    def test_benchmark_reports_exact_rule_expectations_from_metadata(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            jsonl = tmp / "exact.jsonl"
            records = [
                {
                    "id": "exact/hit", "dataset": "exact", "source_file": "fixture",
                    "input": "hit", "correction": "fixed hit", "targets": ["fixed hit"],
                    "edits": [], "labels": ["technical"],
                    "metadata": {"expected_rule_ids": ["rule.expected"]},
                },
                {
                    "id": "exact/miss", "dataset": "exact", "source_file": "fixture",
                    "input": "miss", "correction": "fixed miss", "targets": ["fixed miss"],
                    "edits": [], "labels": ["technical"],
                    "metadata": {"expected_rule_ids": ["rule.expected"]},
                },
                {
                    "id": "exact/clean", "dataset": "exact", "source_file": "fixture",
                    "input": "noise", "correction": "noise", "targets": ["noise"],
                    "edits": [], "labels": ["technical"],
                    "metadata": {"expected_rule_ids": []},
                },
            ]
            jsonl.write_text(
                "".join(json.dumps(record, ensure_ascii=False) + "\n" for record in records),
                encoding="utf-8",
            )
            fake_checker = tmp / "fake_checker.py"
            fake_checker.write_text(
                textwrap.dedent(
                    """
                    #!/usr/bin/env python3
                    import json, pathlib, sys
                    text = pathlib.Path(sys.argv[2]).read_text(encoding='utf-8')
                    issues = []
                    if text == 'hit':
                        issues.append({'rule_id': 'rule.expected'})
                    if text == 'noise':
                        issues.append({'rule_id': 'rule.unexpected'})
                    print(json.dumps(issues))
                    """
                ).strip() + "\n",
                encoding="utf-8",
            )
            fake_checker.chmod(0o755)
            report = tmp / "report.json"
            run_cmd(
                PYTHON, "scripts/eval/benchmark_jsonl.py", "--input", str(jsonl),
                "--checker-bin", str(fake_checker), "--mode", "per-record",
                "--output", str(report),
            )
            exact = json.loads(report.read_text(encoding="utf-8"))["source_exact_rule_expectations"]
        self.assertEqual(exact["evaluated_records"], 3)
        self.assertEqual(exact["expected_rule_occurrences"], 2)
        self.assertEqual(exact["hit_rule_occurrences"], 1)
        self.assertEqual(exact["missing_rule_occurrences"], 1)
        self.assertEqual(exact["unexpected_rule_occurrences"], 1)
        self.assertEqual(exact["rule_recall"], 0.5)
        self.assertEqual(exact["rule_precision"], 0.5)
        expected_rule = exact["by_rule"]["rule.expected"]
        self.assertEqual(expected_rule["expected_rule_occurrences"], 2)
        self.assertEqual(expected_rule["hit_rule_occurrences"], 1)
        self.assertEqual(expected_rule["missing_rule_occurrences"], 1)
        self.assertEqual(expected_rule["rule_recall"], 0.5)
        self.assertEqual(expected_rule["rule_precision"], 1.0)
        unexpected_rule = exact["by_rule"]["rule.unexpected"]
        self.assertEqual(unexpected_rule["unexpected_rule_occurrences"], 1)
        self.assertEqual(unexpected_rule["rule_precision"], 0.0)
        self.assertIsNone(unexpected_rule["rule_recall"])
        self.assertEqual(exact["clean_control_false_positive_rate"], 1.0)
        self.assertEqual(exact["fully_matched_records"], 1)
        self.assertEqual(len(exact["mismatches"]), 2)

    def test_dataset_regression_fixture_uses_benchmark_schema(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fake_checker = tmp / "fake_checker.py"
            fake_checker.write_text("#!/usr/bin/env python3\nprint('[]')\n", encoding="utf-8")
            fake_checker.chmod(0o755)
            report = tmp / "report.json"
            run_cmd(
                PYTHON,
                "scripts/eval/benchmark_jsonl.py",
                "--input",
                "testdata/fixtures/eval/gec_dataset_regressions.jsonl",
                "--checker-bin",
                str(fake_checker),
                "--mode",
                "per-record",
                "--output",
                str(report),
            )
            payload = json.loads(report.read_text(encoding="utf-8"))
        fixture = Path("testdata/fixtures/eval/gec_dataset_regressions.jsonl")
        expected_examples = sum(
            1 for line in fixture.read_text(encoding="utf-8").splitlines() if line.strip()
        )
        self.assertEqual(payload["examples"], expected_examples)
        self.assertEqual(payload["source_diagnostics"], 0)
        self.assertEqual(payload["target_diagnostics"], 0)
