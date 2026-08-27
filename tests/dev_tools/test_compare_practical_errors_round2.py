import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
COMPARATOR = ROOT / "scripts/eval/compare_practical_errors_round2.py"


class ComparePracticalErrorsRound2Test(unittest.TestCase):
    def setUp(self):
        self.tempdir = TemporaryDirectory()
        self.root = Path(self.tempdir.name)
        self.positive = self.root / "positive.jsonl"
        self.clean = self.root / "clean.jsonl"
        self._write_jsonl(
            self.positive,
            [
                {
                    "id": "p1",
                    "input": "bad-one",
                    "correction": "good-one",
                    "metadata": {"expected_auto_fix": True},
                },
                {"id": "p2", "input": "bad-two", "correction": "good-two"},
                {"id": "p3", "input": "bad-three", "correction": "good-three"},
            ],
        )
        self._write_jsonl(
            self.clean,
            [
                {"id": "c1", "input": "clean-one", "correction": "clean-one"},
                {"id": "c2", "input": "clean-two", "correction": "clean-two"},
            ],
        )

    def tearDown(self):
        self.tempdir.cleanup()

    @staticmethod
    def _write_jsonl(path: Path, rows: list[dict]) -> None:
        path.write_text(
            "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
            encoding="utf-8",
        )

    def _checker(self, name: str, issues_by_text: dict[str, list[dict]] | None = None, *, fail: bool = False) -> Path:
        path = self.root / name
        issues_json = json.dumps(issues_by_text or {}, ensure_ascii=False)
        source = f'''#!/usr/bin/env python3
import json
import sys

if {fail!r}:
    print("synthetic checker failure", file=sys.stderr)
    raise SystemExit(7)

issues_by_text = json.loads({issues_json!r})
if len(sys.argv) < 2 or sys.argv[1] != "check-jsonl":
    raise SystemExit(9)
for line in sys.stdin:
    request = json.loads(line)
    response = {{
        "version": 1,
        "id": request["id"],
        "issues": issues_by_text.get(request["text"], []),
    }}
    print(json.dumps(response, ensure_ascii=False, sort_keys=True), flush=True)
'''
        path.write_text(source, encoding="utf-8")
        path.chmod(0o755)
        return path

    @staticmethod
    def _issue(text: str, replacement: str | None = None) -> dict:
        issue = {"rule_id": "test.rule", "span": {"start": 0, "end": len(text.encode("utf-8"))}}
        if replacement is not None:
            issue["replacement"] = replacement
        return issue

    def _run(self, baseline: Path, candidate: Path) -> tuple[subprocess.CompletedProcess[str], dict]:
        proc = subprocess.run(
            [
                sys.executable,
                str(COMPARATOR),
                str(baseline),
                str(candidate),
                str(self.positive),
                str(self.clean),
            ],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
        )
        return proc, json.loads(proc.stdout)

    def test_improvement(self):
        baseline = self._checker("baseline", {"bad-one": [self._issue("bad-one", "good-one")]})
        candidate = self._checker(
            "candidate",
            {
                "bad-one": [self._issue("bad-one", "good-one")],
                "bad-two": [self._issue("bad-two", "good-two")],
            },
        )
        proc, summary = self._run(baseline, candidate)

        self.assertEqual(proc.returncode, 0)
        self.assertEqual(summary["positive_detections"], {"baseline": 1, "candidate": 2})
        self.assertAlmostEqual(summary["recall_delta"], 1 / 3)
        self.assertEqual(summary["fp_delta"], 0)
        self.assertEqual(summary["overall_status"], "improvement")

    def test_regression(self):
        baseline = self._checker(
            "baseline",
            {
                "bad-one": [self._issue("bad-one")],
                "bad-two": [self._issue("bad-two")],
            },
        )
        candidate = self._checker("candidate", {"bad-one": [self._issue("bad-one")]})
        proc, summary = self._run(baseline, candidate)

        self.assertEqual(proc.returncode, 2)
        self.assertLess(summary["recall_delta"], 0)
        self.assertEqual(summary["overall_status"], "regression")

    def test_no_change_is_deterministic(self):
        baseline = self._checker("baseline", {"bad-one": [self._issue("bad-one")]})
        candidate = self._checker("candidate", {"bad-one": [self._issue("bad-one")]})
        first, summary = self._run(baseline, candidate)
        second, second_summary = self._run(baseline, candidate)

        self.assertEqual(first.returncode, 0)
        self.assertEqual(first.stdout, second.stdout)
        self.assertEqual(summary, second_summary)
        self.assertEqual(summary["recall_delta"], 0.0)
        self.assertEqual(summary["fp_delta"], 0)
        self.assertEqual(summary["overall_status"], "no_change")

    def test_recall_gain_with_new_false_positive_is_suspicious(self):
        baseline = self._checker("baseline", {"bad-one": [self._issue("bad-one")]})
        candidate = self._checker(
            "candidate",
            {
                "bad-one": [self._issue("bad-one")],
                "bad-two": [self._issue("bad-two")],
                "clean-one": [self._issue("clean-one")],
            },
        )
        proc, summary = self._run(baseline, candidate)

        self.assertEqual(proc.returncode, 2)
        self.assertGreater(summary["recall_delta"], 0)
        self.assertEqual(summary["fp_delta"], 1)
        self.assertEqual(summary["overall_status"], "suspicious")

    def test_baseline_checker_failure(self):
        baseline = self._checker("baseline", fail=True)
        candidate = self._checker("candidate", {"bad-one": [self._issue("bad-one")]})
        proc, summary = self._run(baseline, candidate)

        self.assertEqual(proc.returncode, 1)
        self.assertEqual(summary["baseline_command_failures"], 1)
        self.assertEqual(summary["candidate_command_failures"], 0)
        self.assertIsNone(summary["recall_delta"])
        self.assertEqual(summary["overall_status"], "error")

    def test_candidate_checker_failure(self):
        baseline = self._checker("baseline", {"bad-one": [self._issue("bad-one")]})
        candidate = self._checker("candidate", fail=True)
        proc, summary = self._run(baseline, candidate)

        self.assertEqual(proc.returncode, 1)
        self.assertEqual(summary["baseline_command_failures"], 0)
        self.assertEqual(summary["candidate_command_failures"], 1)
        self.assertIsNone(summary["fp_delta"])
        self.assertEqual(summary["overall_status"], "error")

    def test_fix_success_delta_when_metadata_allows(self):
        baseline = self._checker("baseline", {"bad-one": [self._issue("bad-one", "wrong-one")]})
        candidate = self._checker("candidate", {"bad-one": [self._issue("bad-one", "good-one")]})
        proc, summary = self._run(baseline, candidate)

        self.assertEqual(proc.returncode, 0)
        self.assertEqual(summary["fix_evaluable_records"], 1)
        self.assertEqual(summary["fix_successes"], {"baseline": 0, "candidate": 1})
        self.assertEqual(summary["fix_success_delta"], 1)
        self.assertEqual(summary["fix_success_rate_delta"], 1.0)
        self.assertEqual(summary["overall_status"], "improvement")

    def test_flag_interface_writes_same_json(self):
        baseline = self._checker("baseline")
        candidate = self._checker("candidate")
        output = self.root / "summary.json"
        proc = subprocess.run(
            [
                sys.executable,
                str(COMPARATOR),
                "--baseline-checker",
                str(baseline),
                "--candidate-checker",
                str(candidate),
                "--positive-corpus",
                str(self.positive),
                "--clean-corpus",
                str(self.clean),
                "--json-out",
                str(output),
            ],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
        )

        self.assertEqual(proc.returncode, 0)
        self.assertEqual(proc.stdout, output.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
