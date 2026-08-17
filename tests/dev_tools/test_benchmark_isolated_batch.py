import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest


class BenchmarkIsolatedBatchTest(unittest.TestCase):
    def test_isolated_batch_reuses_one_checker_process_without_cross_record_context(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            records = []
            for index, text in enumerate(
                [
                    "Чистый текст.",
                    "Первая строка.\nЗдесь ошибка.",
                    "Ещё чисто.",
                    "Снова ошибка.",
                    "Финальный чистый текст.",
                ]
            ):
                records.append(
                    {
                        "id": f"fixture/{index}",
                        "dataset": "fixture",
                        "source_file": "fixture",
                        "input": text,
                        "correction": text,
                        "targets": [text],
                        "edits": [],
                        "labels": ["clean"],
                        "metadata": {},
                    }
                )
            jsonl = tmp / "records.jsonl"
            jsonl.write_text(
                "".join(json.dumps(record, ensure_ascii=False) + "\n" for record in records),
                encoding="utf-8",
            )
            calls = tmp / "calls.txt"
            checker = tmp / "checker.py"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json, sys\n"
                "from pathlib import Path\n"
                f"Path({str(calls)!r}).open('a', encoding='utf-8').write(sys.argv[1] + '\\n')\n"
                "command = sys.argv[1]\n"
                "if command != 'check-jsonl':\n"
                "    raise SystemExit('expected check-jsonl')\n"
                "for raw in sys.stdin:\n"
                "    request = json.loads(raw)\n"
                "    text = request['text']\n"
                "    issues = []\n"
                "    if 'ошибка' in text:\n"
                "        line = next(i for i, value in enumerate(text.splitlines(), 1) if 'ошибка' in value)\n"
                "        issues.append({\n"
                "            'rule_id': 'ru.grammar.fixture',\n"
                "            'start': {'line': line, 'column': 1},\n"
                "            'end': {'line': line, 'column': 2},\n"
                "            'excerpt': 'ошибка',\n"
                "        })\n"
                "    print(json.dumps({'version': 1, 'id': request['id'], 'issues': issues}, ensure_ascii=False))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            report = tmp / "report.json"
            completed = subprocess.run(
                [
                    sys.executable,
                    "scripts/eval/benchmark_jsonl.py",
                    "--input",
                    str(jsonl),
                    "--checker-bin",
                    str(checker),
                    "--mode",
                    "isolated-batch",
                    "--batch-size",
                    "5",
                    "--output",
                    str(report),
                ],
                text=True,
                capture_output=True,
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            payload = json.loads(report.read_text(encoding="utf-8"))
            call_lines = calls.read_text(encoding="utf-8").splitlines()

        self.assertEqual(payload["mode"], "isolated-batch")
        self.assertEqual(payload["source_diagnostics"], 2)
        self.assertEqual(payload["source_issues_by_rule_id"], {"ru.grammar.fixture": 2})
        self.assertEqual(payload["runtime"]["checker_invocations"], 1)
        self.assertEqual(call_lines, ["check-jsonl"])
        examples = payload["source_diagnostic_examples_by_rule_id"]["ru.grammar.fixture"]
        self.assertEqual([example["id"] for example in examples], ["fixture/1", "fixture/3"])
        self.assertEqual(examples[0]["issues"][0]["start"]["line"], 2)
        self.assertEqual(examples[1]["issues"][0]["start"]["line"], 1)

    def test_isolated_batch_rejects_wrong_number_of_checker_rows(self):
        with TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            records = []
            for index in range(2):
                text = f"Текст {index}."
                records.append(
                    {
                        "id": f"fixture/{index}",
                        "dataset": "fixture",
                        "source_file": "fixture",
                        "input": text,
                        "correction": text,
                        "targets": [text],
                        "edits": [],
                        "labels": ["clean"],
                        "metadata": {},
                    }
                )
            jsonl = tmp / "records.jsonl"
            jsonl.write_text(
                "".join(json.dumps(record, ensure_ascii=False) + "\n" for record in records),
                encoding="utf-8",
            )
            checker = tmp / "checker.py"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json, sys\n"
                "requests = [json.loads(line) for line in sys.stdin]\n"
                "if requests:\n"
                "    print(json.dumps({'version': 1, 'id': requests[0]['id'], 'issues': []}))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            completed = subprocess.run(
                [
                    sys.executable,
                    "scripts/eval/benchmark_jsonl.py",
                    "--input",
                    str(jsonl),
                    "--checker-bin",
                    str(checker),
                    "--mode",
                    "isolated-batch",
                    "--batch-size",
                    "2",
                ],
                text=True,
                capture_output=True,
            )

        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("check-jsonl returned 1 rows for 2 input records", completed.stderr)


if __name__ == "__main__":
    unittest.main()
