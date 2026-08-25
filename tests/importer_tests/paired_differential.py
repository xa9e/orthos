from __future__ import annotations

import json
import tempfile
import textwrap
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, run_cmd


class PairedDifferentialEvaluationTests(unittest.TestCase):
    def test_pair_delta_subtracts_clean_baseline_and_scores_mapped_rule(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dataset = tmp / "pairs.jsonl"
            rows = [
                self._row("pair/hit", "bad-hit", "good-hit", ["ru.fixture.expected"]),
                self._row("pair/miss", "bad-miss", "good-miss", ["ru.fixture.expected"]),
                self._row("pair/unmapped", "bad-novel", "good-novel", []),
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
                    rules = []
                    if text in {'bad-hit', 'good-hit', 'bad-miss', 'good-miss'}:
                        rules.append('ru.fixture.baseline')
                    if text == 'bad-hit':
                        rules.append('ru.fixture.expected')
                    if text == 'bad-novel':
                        rules.append('ru.fixture.novel')
                    print(json.dumps([
                        {'rule_id': rule, 'span': {'start': 0, 'end': len(text.encode('utf-8'))}}
                        for rule in rules
                    ]))
                    """
                ).strip()
                + "\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            report = tmp / "report.json"
            dumps = tmp / "dumps"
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
                str(dumps),
            )

            payload = json.loads(report.read_text(encoding="utf-8"))
            paired = payload["paired_differential"]
            self.assertEqual(paired["paired_records"], 3)
            self.assertEqual(paired["introduced_diagnostic_records"], 2)
            self.assertEqual(paired["target_baseline_diagnostic_records"], 2)
            self.assertEqual(paired["mapped_pairs"], 2)
            self.assertEqual(paired["mapped_pair_hits"], 1)
            self.assertEqual(paired["mapped_pair_misses"], 1)
            self.assertEqual(paired["mapped_pair_recall"], 0.5)
            self.assertEqual(
                paired["introduced_issues_by_rule_id"],
                {"ru.fixture.expected": 1, "ru.fixture.novel": 1},
            )
            details = [
                json.loads(line)
                for line in (dumps / "paired-differential.jsonl")
                .read_text(encoding="utf-8")
                .splitlines()
            ]
            self.assertEqual([row["id"] for row in details], ["pair/hit", "pair/miss", "pair/unmapped"])
            self.assertTrue(details[0]["mapped_pair_hit"])
            self.assertFalse(details[1]["mapped_pair_hit"])
            self.assertIsNone(details[2]["mapped_pair_hit"])
            self.assertEqual(details[0]["introduced_rule_counts"], {"ru.fixture.expected": 1})
            self.assertEqual(details[1]["introduced_rule_counts"], {})

    @staticmethod
    def _row(record_id: str, source: str, target: str, mapping: list[str]) -> dict:
        return {
            "id": record_id,
            "dataset": "paired-fixture",
            "source_file": "fixture",
            "input": source,
            "correction": target,
            "targets": [target],
            "edits": [],
            "labels": [],
            "metadata": {
                "paired_differential": True,
                "orthos_rule_mapping": mapping,
                "expected_issues": [],
            },
        }


if __name__ == "__main__":
    unittest.main()
