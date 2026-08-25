from __future__ import annotations

import csv
import json
import tempfile
import textwrap
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, run_cmd


class OccurrenceEvaluationTests(unittest.TestCase):
    def test_expected_issues_match_one_to_one_and_write_complete_dumps(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dataset = tmp / "occurrences.jsonl"
            rows = [
                {
                    "id": "paired/tp",
                    "dataset": "fixture",
                    "source_file": "fixture",
                    "input": "ошбка",
                    "correction": "ошибка",
                    "targets": ["ошибка"],
                    "edits": [],
                    "labels": ["spelling"],
                    "metadata": {
                        "expected_issues": [
                            {
                                "start": 0,
                                "end": 10,
                                "rule_ids_any_of": ["ru.fixture.spelling"],
                                "replacement_any_of": ["ошибка"],
                            }
                        ]
                    },
                },
                {
                    "id": "paired/fn",
                    "dataset": "fixture",
                    "source_file": "fixture",
                    "input": "пропуск",
                    "correction": "исправлено",
                    "targets": ["исправлено"],
                    "edits": [],
                    "labels": ["grammar"],
                    "metadata": {
                        "expected_issues": [
                            {
                                "start": 0,
                                "end": 14,
                                "rule_ids_any_of": ["ru.fixture.missing"],
                            }
                        ]
                    },
                },
                {
                    "id": "paired/fp",
                    "dataset": "fixture",
                    "source_file": "fixture",
                    "input": "чисто",
                    "correction": "чисто",
                    "targets": ["чисто"],
                    "edits": [],
                    "labels": [],
                    "metadata": {"expected_issues": []},
                },
            ]
            dataset.write_text(
                "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
                encoding="utf-8",
            )
            checker = tmp / "fake-checker.py"
            checker.write_text(
                textwrap.dedent(
                    """
                    #!/usr/bin/env python3
                    import json, pathlib, sys
                    text = pathlib.Path(sys.argv[2]).read_text(encoding='utf-8')
                    issues=[]
                    if 'ошбка' in text:
                        issues.append({
                            'rule_id':'ru.fixture.spelling',
                            'span':{'start':0,'end':10},
                            'replacement':'ошибка',
                        })
                    if text == 'чисто':
                        issues.append({
                            'rule_id':'ru.fixture.false-positive',
                            'span':{'start':0,'end':5},
                            'replacement':'',
                        })
                    print(json.dumps(issues, ensure_ascii=False))
                    """
                ).strip()
                + "\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            report = tmp / "report.json"
            dump_dir = tmp / "dumps"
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
                str(report),
                "--diagnostic-dump-dir",
                str(dump_dir),
            )
            payload = json.loads(report.read_text(encoding="utf-8"))
            occurrence = payload["source_occurrence_expectations"]
            self.assertEqual(occurrence["tp"], 1)
            self.assertEqual(occurrence["fn"], 1)
            self.assertEqual(occurrence["fp"], 1)
            self.assertEqual(occurrence["precision"], 0.5)
            self.assertEqual(occurrence["recall"], 0.5)
            self.assertEqual(occurrence["clean_control_records"], 1)
            self.assertNotIn("_occurrence_details", payload)

            tp = [json.loads(line) for line in (dump_dir / "tp.jsonl").read_text(encoding="utf-8").splitlines()]
            fn = [json.loads(line) for line in (dump_dir / "fn.jsonl").read_text(encoding="utf-8").splitlines()]
            fp = [json.loads(line) for line in (dump_dir / "fp.jsonl").read_text(encoding="utf-8").splitlines()]
            self.assertEqual([row["id"] for row in tp], ["paired/tp"])
            self.assertEqual([row["id"] for row in fn], ["paired/fn"])
            self.assertEqual([row["id"] for row in fp], ["paired/fp"])
            with (dump_dir / "by-rule.csv").open(encoding="utf-8", newline="") as src:
                by_rule = {row["rule"]: row for row in csv.DictReader(src)}
            self.assertEqual(by_rule["ru.fixture.spelling"]["tp"], "1")
            self.assertEqual(by_rule["ru.fixture.missing"]["fn"], "1")
            self.assertEqual(by_rule["ru.fixture.false-positive"]["fp"], "1")


    def test_wider_diagnostic_replacement_matches_when_it_reconstructs_clean_target(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dataset = tmp / "context-replacement.jsonl"
            bad = "Для человеком не такие дома строят."
            good = "Для человека не такие дома строят."
            bad_word_start = len("Для ".encode("utf-8"))
            row = {
                "id": "context/1",
                "dataset": "fixture",
                "source_file": "fixture",
                "input": bad,
                "correction": good,
                "targets": [good],
                "edits": [],
                "labels": [],
                "metadata": {
                    "expected_issues": [
                        {
                            "start": bad_word_start,
                            "end": bad_word_start + len("человеком".encode("utf-8")),
                            "rule_ids_any_of": ["ru.fixture.government"],
                            "replacement_any_of": ["человека"],
                        }
                    ]
                },
            }
            dataset.write_text(json.dumps(row, ensure_ascii=False) + "\n", encoding="utf-8")
            checker = tmp / "fake-checker.py"
            context_end = len("Для человеком".encode("utf-8"))
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json\n"
                f"print(json.dumps([{{'rule_id':'ru.fixture.government','span':{{'start':0,'end':{context_end}}},'replacement':'Для человека'}}], ensure_ascii=False))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            report = tmp / "report.json"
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
                str(report),
            )
            occurrence = json.loads(report.read_text(encoding="utf-8"))["source_occurrence_expectations"]
            self.assertEqual((occurrence["tp"], occurrence["fn"], occurrence["fp"]), (1, 0, 0))
            self.assertEqual(occurrence["replacement_evaluable"], 1)
            self.assertEqual(occurrence["replacement_correct"], 1)
            self.assertEqual(occurrence["replacement_accuracy"], 1.0)

    def test_duplicate_rule_occurrences_require_two_diagnostics(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dataset = tmp / "duplicate.jsonl"
            row = {
                "id": "duplicate/1",
                "dataset": "fixture",
                "source_file": "fixture",
                "input": "аа бб",
                "correction": "аа, бб",
                "targets": ["аа, бб"],
                "edits": [],
                "labels": [],
                "metadata": {
                    "expected_issues": [
                        {"start": 2, "end": 3, "rule_ids_any_of": ["ru.fixture.comma"]},
                        {"start": 4, "end": 5, "rule_ids_any_of": ["ru.fixture.comma"]},
                    ]
                },
            }
            dataset.write_text(json.dumps(row, ensure_ascii=False) + "\n", encoding="utf-8")
            checker = tmp / "fake-checker.py"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json, sys\n"
                "print(json.dumps([{'rule_id':'ru.fixture.comma','span':{'start':2,'end':3}}]))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            report = tmp / "report.json"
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
                str(report),
            )
            occurrence = json.loads(report.read_text(encoding="utf-8"))["source_occurrence_expectations"]
            self.assertEqual(occurrence["gold_issues"], 2)
            self.assertEqual(occurrence["tp"], 1)
            self.assertEqual(occurrence["fn"], 1)
            self.assertEqual(occurrence["fp"], 0)


if __name__ == "__main__":
    unittest.main()
