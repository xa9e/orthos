from __future__ import annotations

import json
import tempfile
import textwrap
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, run_cmd


class OccurrenceEvaluationLayerTests(unittest.TestCase):
    def test_overlapping_wrong_rule_counts_as_location_hit_but_strict_miss(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dataset = tmp / "wrong-rule.jsonl"
            row = {
                "id": "layers/wrong-rule",
                "dataset": "fixture",
                "source_file": "fixture",
                "input": "ошбка",
                "correction": "ошибка",
                "targets": ["ошибка"],
                "edits": [],
                "labels": [],
                "metadata": {
                    "expected_issues": [
                        {
                            "start": 0,
                            "end": len("ошбка".encode("utf-8")),
                            "rule_ids_any_of": ["ru.fixture.expected"],
                            "replacement_any_of": ["ошибка"],
                        }
                    ]
                },
            }
            dataset.write_text(json.dumps(row, ensure_ascii=False) + "\n", encoding="utf-8")
            checker = tmp / "checker.py"
            checker.write_text(
                textwrap.dedent(
                    """
                    #!/usr/bin/env python3
                    import json
                    print(json.dumps([{
                        'rule_id': 'ru.fixture.other',
                        'span': {'start': 0, 'end': 10},
                        'replacement': 'ошибка',
                    }], ensure_ascii=False))
                    """
                ).strip()
                + "\n",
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
            self.assertEqual(occurrence["location_tp"], 1)
            self.assertEqual(occurrence["location_fn"], 0)
            self.assertEqual(occurrence["rule_evaluable_location_matches"], 1)
            self.assertEqual(occurrence["rule_correct"], 0)
            self.assertEqual(occurrence["rule_incorrect"], 1)
            self.assertEqual(occurrence["rule_accuracy"], 0.0)
            self.assertEqual((occurrence["tp"], occurrence["fn"], occurrence["fp"]), (0, 1, 1))

    def test_wider_diagnostic_replacement_is_rejected_when_clean_target_is_not_reconstructed(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dataset = tmp / "wrong-context-replacement.jsonl"
            bad = "Для человеком не такие дома строят."
            good = "Для человека не такие дома строят."
            start = len("Для ".encode("utf-8"))
            row = {
                "id": "context/wrong",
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
                            "start": start,
                            "end": start + len("человеком".encode("utf-8")),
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
                f"print(json.dumps([{{'rule_id':'ru.fixture.government','span':{{'start':0,'end':{context_end}}},'replacement':'Для человеку'}}], ensure_ascii=False))\n",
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
            self.assertEqual(occurrence["replacement_correct"], 0)
            self.assertEqual(occurrence["replacement_incorrect"], 1)
            self.assertEqual(occurrence["replacement_accuracy"], 0.0)



if __name__ == "__main__":
    unittest.main()
