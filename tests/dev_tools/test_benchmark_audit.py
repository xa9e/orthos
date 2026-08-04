import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest


class BenchmarkAuditTest(unittest.TestCase):
    def test_report_separates_audited_and_missing_expectations(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            text = "Проблема решилось."
            jsonl = tmp / "clean.jsonl"
            jsonl.write_text(
                json.dumps(
                    {
                        "id": "clean/1",
                        "dataset": "clean",
                        "source_file": "fixture",
                        "input": text,
                        "correction": text,
                        "targets": [text],
                        "edits": [],
                        "labels": ["clean"],
                        "metadata": {},
                    },
                    ensure_ascii=False,
                )
                + "\n",
                encoding="utf-8",
            )
            checker = tmp / "checker.py"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json\n"
                "print(json.dumps([{'rule_id': 'ru.grammar.subject_predicate_agreement_basic', "
                "'start': {'line': 1, 'column': 1}, 'end': {'line': 1, 'column': 9}, "
                "'excerpt': 'Проблема'}], ensure_ascii=False))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            audit = tmp / "audit.tsv"
            audit.write_text(
                "clean/1\tru.grammar.subject_predicate_agreement_basic\tsource_error\tconfirmed source mismatch\n"
                "clean/2\tru.grammar.repeated_word\tneeds_review\texpected drift sentinel\n",
                encoding="utf-8",
            )
            report = tmp / "report.json"
            subprocess.run(
                [
                    sys.executable,
                    "scripts/eval/benchmark_jsonl.py",
                    "--input",
                    str(jsonl),
                    "--checker-bin",
                    str(checker),
                    "--audit-expectations",
                    str(audit),
                    "--output",
                    str(report),
                ],
                check=True,
                text=True,
                capture_output=True,
            )
            payload = json.loads(report.read_text(encoding="utf-8"))

        audited = payload["source_diagnostic_audit"]
        self.assertEqual(audited["expectation_count"], 2)
        self.assertEqual(audited["observed_expectation_count"], 1)
        self.assertEqual(audited["diagnostics_by_verdict"]["source_error"], 1)
        self.assertEqual(audited["unaudited_diagnostics"], 0)
        self.assertEqual(
            [(item["record_id"], item["rule_id"]) for item in audited["missing_expectations"]],
            [("clean/2", "ru.grammar.repeated_word")],
        )
        self.assertEqual(payload["configuration"]["audit_expectations"], str(audit))

    def test_unknown_audit_verdict_is_rejected(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            jsonl = tmp / "clean.jsonl"
            jsonl.write_text("", encoding="utf-8")
            audit = tmp / "audit.tsv"
            audit.write_text(
                "clean/1\tru.grammar.repeated_word\tunknown\tnote\n",
                encoding="utf-8",
            )
            completed = subprocess.run(
                [
                    sys.executable,
                    "scripts/eval/benchmark_jsonl.py",
                    "--input",
                    str(jsonl),
                    "--audit-expectations",
                    str(audit),
                ],
                text=True,
                capture_output=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("unknown verdict", completed.stderr)

    def test_committed_opencorpora_audit_is_valid(self):
        # Loading through a zero-record run exercises the same strict parser used by benchmarks.
        with TemporaryDirectory() as tmpdir:
            empty = Path(tmpdir) / "empty.jsonl"
            empty.write_text("", encoding="utf-8")
            completed = subprocess.run(
                [
                    sys.executable,
                    "scripts/eval/benchmark_jsonl.py",
                    "--input",
                    str(empty),
                    "--audit-expectations",
                    "data/eval/opencorpora_grammar_audit.tsv",
                ],
                text=True,
                capture_output=True,
            )
        self.assertEqual(completed.returncode, 0, completed.stderr)


if __name__ == "__main__":
    unittest.main()
