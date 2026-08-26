from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

from tests.importer_tests.support import PYTHON, run_cmd

class BenchmarkOrchestrationTests(unittest.TestCase):
    def test_run_benchmark_dry_run_uses_registry_and_local_archive(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            output_dir = tmp / "out"
            report_dir = tmp / "reports"
            proc = run_cmd(
                PYTHON,
                "scripts/eval/run_benchmark.py",
                "--dataset",
                "rlc-annotated",
                "--archive",
                "testdata/fixtures/import/rlc-annotated",
                "--output-dir",
                str(output_dir),
                "--report-dir",
                str(report_dir),
                "--checker-bin",
                "fake-checker",
                "--gate-config",
                "ci/release-gate.json",
                "--dry-run",
            )
        self.assertIn("scripts/import/rlc_annotated.py", proc.stdout)
        self.assertIn("scripts/eval/benchmark_jsonl.py", proc.stdout)
        self.assertIn("data/eval/gec/rlc-annotated.jsonl", proc.stdout)
        self.assertIn("--gate-config ci/release-gate.json", proc.stdout)
        self.assertIn("--isolated-protocol jsonl", proc.stdout)

    def test_technical_benchmark_orchestrator_runs_clean_and_injected_gates(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            work_dir = Path(tmpdir) / "technical"
            proc = run_cmd(
                PYTHON,
                "scripts/eval/run_technical_benchmark.py",
                "--input",
                "testdata/fixtures/import/technical-prose",
                "--work-dir",
                str(work_dir),
                "--checker-bin",
                "target/debug/orthos",
            )
            summary = __import__("json").loads((work_dir / "summary.json").read_text(encoding="utf-8"))

        self.assertIn("Technical benchmark gate passed", proc.stdout)
        self.assertEqual(summary["clean"]["clean_control_false_positive_rate"], 0.0)
        self.assertEqual(summary["clean"]["diagnostics"], 0)
        self.assertEqual(summary["injected"]["exact_rule_precision"], 1.0)
        self.assertEqual(summary["injected"]["exact_rule_recall"], 1.0)
        self.assertEqual(summary["injected"]["corrected_target_diagnostics"], 0)
        self.assertEqual(summary["injected_fixability"]["exact_fix_rate"], 1.0)
        self.assertEqual(summary["injected_fixability"]["required_exact_fix_rate"], 1.0)

    def test_self_doc_benchmark_accepts_quiet_russian_markdown_tree(self) -> None:
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            root = tmp / "repo"
            (root / "docs").mkdir(parents=True)
            (root / "README.ru.md").write_text("# Проект\n", encoding="utf-8")
            (root / "docs" / "guide.ru.md").write_text("# Руководство\n", encoding="utf-8")
            checker = tmp / "quiet-checker"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json, sys\n"
                "paths=[]\n"
                "for value in sys.argv[2:]:\n"
                "    if value.startswith('--'):\n"
                "        break\n"
                "    paths.append(value)\n"
                "for path in paths:\n"
                "    print(json.dumps({'path': path, 'issues': []}))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            report = tmp / "report.json"
            proc = run_cmd(
                PYTHON,
                "scripts/eval/run_self_doc_benchmark.py",
                "--root",
                str(root),
                "--checker-bin",
                str(checker),
                "--output",
                str(report),
            )
            summary = __import__("json").loads(report.read_text(encoding="utf-8"))

        self.assertIn("Self-doc benchmark gate passed", proc.stdout)
        self.assertEqual(summary["files"], 2)
        self.assertEqual(summary["diagnostics"], 0)

    def test_fixability_benchmark_reports_exact_proxy_and_clean_metrics(self) -> None:
        import json
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fixture = tmp / "fixture.jsonl"
            report = tmp / "report.json"
            checker = tmp / "fake-fixer"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import hashlib, json, sys\n"
                "source=sys.stdin.read()\n"
                "mapping={'500мс':'500 мс','сервис сервис':'сервис другой','ошибка':'другое'}\n"
                "fixed=mapping.get(source, source)\n"
                "skipped=[{'rule_id':'fake.detected'}] if source == 'неисправлено' else []\n"
                "payload={\n"
                " 'changed': fixed != source, 'text': fixed,\n"
                " 'source_sha256': hashlib.sha256(source.encode()).hexdigest(),\n"
                " 'result_sha256': hashlib.sha256(fixed.encode()).hexdigest(),\n"
                " 'applied_fixes': int(fixed != source), 'stages': int(fixed != source),\n"
                " 'stage_fixes': [], 'skipped': skipped}\n"
                "print(json.dumps(payload, ensure_ascii=False))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            rows = [
                {
                    "id": "required/1", "input": "500мс", "correction": "500 мс",
                    "dataset": "toy", "task": "repair", "labels": ["spacing"],
                    "metadata": {"expected_auto_fix": True, "expected_rule_ids": ["fake.spacing"]},
                },
                {
                    "id": "advisory/alternate", "input": "сервис сервис", "correction": "сервис",
                    "targets": ["сервис", "сервис другой"], "dataset": "toy",
                    "task": "repair", "labels": ["style"],
                    "metadata": {"expected_auto_fix": False, "expected_rule_ids": ["fake.style"]},
                },
                {
                    "id": "advisory/incorrect", "input": "ошибка", "correction": "исправлено",
                    "dataset": "toy", "task": "repair", "labels": ["grammar"],
                    "metadata": {"expected_auto_fix": False, "expected_rule_ids": ["fake.grammar"]},
                },
                {
                    "id": "advisory/noop", "input": "неисправлено", "correction": "исправлено2",
                    "dataset": "toy", "task": "repair", "labels": ["grammar"],
                    "metadata": {"expected_auto_fix": False, "expected_rule_ids": ["fake.noop"]},
                },
                {
                    "id": "clean/1", "input": "чисто", "correction": "чисто",
                    "dataset": "toy-clean", "task": "preserve", "labels": ["clean"],
                    "metadata": {"expected_rule_ids": []},
                },
            ]
            fixture.write_text(
                "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows),
                encoding="utf-8",
            )
            proc = run_cmd(
                PYTHON, "scripts/eval/benchmark_fixability.py",
                "--input", str(fixture), "--checker-bin", str(checker),
                "--mode", "process",
                "--output", str(report),
            )
            summary = json.loads(report.read_text(encoding="utf-8"))

        exact = summary["metrics"]["exact"]
        proxy = summary["metrics"]["proxy"]
        self.assertIn("Fix quality benchmark gate passed", proc.stdout)
        self.assertEqual(exact["dirty_total"], 4)
        self.assertEqual(exact["expected_auto_fixable"], 1)
        self.assertEqual(exact["exact_target_reached"], 1)
        self.assertEqual(exact["expected_fix_success_rate"], 1.0)
        self.assertEqual(exact["dirty_unchanged"], 1)
        self.assertEqual(exact["dirty_changed_but_wrong_target"], 2)
        self.assertEqual(exact["documented_alternate_target_reached"], 1)
        self.assertEqual(exact["incorrect_alternate_correction"], 1)
        self.assertEqual(exact["clean_preserved"], 1)
        self.assertEqual(exact["clean_changed_harmful_edit"], 0)
        self.assertEqual(exact["clean_preservation_rate"], 1.0)
        self.assertEqual(exact["overcorrection_rate"], 0.0)
        self.assertEqual(exact["idempotence_rate"], 1.0)
        self.assertEqual(proxy["detection_but_fix_did_nothing"], 1)
        self.assertEqual(summary["required_exact_fix_rate"], 1.0)
        self.assertTrue(summary["gate"]["passed"])
        self.assertEqual(
            summary["breakdowns"]["by_dataset"]["toy"]["exact"]["dirty_total"],
            4,
        )
        self.assertEqual(
            summary["breakdowns"]["by_expected_rule"]["fake.spacing"]["exact"]["exact_target_reached"],
            1,
        )
        self.assertEqual(
            summary["breakdowns"]["by_task"]["preserve"]["exact"]["clean_preserved"],
            1,
        )

    def test_fixability_benchmark_fails_on_harmful_clean_edit(self) -> None:
        import json
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fixture = tmp / "fixture.jsonl"
            report = tmp / "report.json"
            checker = tmp / "overcorrecting-fixer"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import hashlib, json, sys\n"
                "source=sys.stdin.read()\n"
                "fixed='лишняя правка' if source == 'чисто' else source\n"
                "print(json.dumps({\n"
                " 'changed': fixed != source, 'text': fixed,\n"
                " 'source_sha256': hashlib.sha256(source.encode()).hexdigest(),\n"
                " 'result_sha256': hashlib.sha256(fixed.encode()).hexdigest(),\n"
                " 'applied_fixes': int(fixed != source), 'stages': int(fixed != source),\n"
                " 'stage_fixes': [], 'skipped': []}, ensure_ascii=False))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            fixture.write_text(
                json.dumps(
                    {
                        "id": "clean/harm", "input": "чисто", "correction": "чисто",
                        "dataset": "clean", "labels": ["clean"],
                        "metadata": {"expected_rule_ids": []},
                    },
                    ensure_ascii=False,
                )
                + "\n",
                encoding="utf-8",
            )
            proc = subprocess.run(
                [
                    PYTHON, "scripts/eval/benchmark_fixability.py",
                    "--input", str(fixture), "--checker-bin", str(checker),
                    "--mode", "process", "--output", str(report),
                ],
                cwd=Path(__file__).resolve().parents[2],
                text=True,
                capture_output=True,
                check=False,
            )
            summary = json.loads(report.read_text(encoding="utf-8"))

        self.assertEqual(proc.returncode, 2)
        exact = summary["metrics"]["exact"]
        self.assertEqual(exact["clean_total"], 1)
        self.assertEqual(exact["clean_changed_harmful_edit"], 1)
        self.assertEqual(exact["clean_preservation_rate"], 0.0)
        self.assertEqual(exact["overcorrection_rate"], 1.0)
        self.assertFalse(summary["gate"]["passed"])
        self.assertEqual(summary["gate"]["harmful_clean_edit_ids"], ["clean/harm"])

    def test_self_doc_exporter_creates_explicit_clean_controls(self) -> None:
        import json
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            root = tmp / "repo"
            (root / "docs").mkdir(parents=True)
            (root / "README.ru.md").write_text("# Проект\n", encoding="utf-8")
            (root / "docs" / "guide.ru.md").write_text("# Руководство\n\nAPI работает.\n", encoding="utf-8")
            output = tmp / "self-doc.jsonl"
            run_cmd(
                PYTHON, "scripts/eval/export_self_doc_jsonl.py",
                "--root", str(root), "--output", str(output),
            )
            rows = [json.loads(line) for line in output.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(len(rows), 2)
        self.assertTrue(all(r["input"] == r["correction"] for r in rows))
        self.assertTrue(all(r["metadata"]["expected_rule_ids"] == [] for r in rows))
        self.assertTrue(all(r["metadata"]["self_dogfood"] is True for r in rows))

    def test_isolated_batch_preserves_multiline_records_and_tabs(self) -> None:
        import json
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            fixture = tmp / "fixture.jsonl"
            report = tmp / "report.json"
            checker = tmp / "fake-checker"
            checker.write_text(
                "#!/usr/bin/env python3\n"
                "import json,sys\n"
                "sub=sys.argv[1]\n"
                "if sub!='check-jsonl':\n"
                "    raise SystemExit(2)\n"
                "for raw in sys.stdin:\n"
                "    request=json.loads(raw)\n"
                "    text=request['text']\n"
                "    issues=[]\n"
                "    if 'BAD\\nOK' in text:\n"
                "        issues.append({'rule_id':'test.multiline','severity':'warning','span':{'start':0,'end':3},'start':{'line':1,'column':1},'end':{'line':1,'column':4}})\n"
                "    if '\\t' in text:\n"
                "        issues.append({'rule_id':'test.tab','severity':'warning','span':{'start':0,'end':1},'start':{'line':1,'column':1},'end':{'line':1,'column':2}})\n"
                "    print(json.dumps({'version':1,'id':request['id'],'issues':issues}))\n",
                encoding="utf-8",
            )
            checker.chmod(0o755)
            rows = [
                {
                    "id": "multiline/1",
                    "dataset": "test",
                    "source_file": "fixture.md",
                    "input": "BAD\nOK",
                    "correction": "GOOD\nOK",
                    "targets": ["GOOD\nOK"],
                    "labels": ["test"],
                    "edits": [],
                    "metadata": {"expected_rule_ids": ["test.multiline"]},
                },
                {
                    "id": "tab/1",
                    "dataset": "test",
                    "source_file": "fixture.txt",
                    "input": "A\tB",
                    "correction": "A B",
                    "targets": ["A B"],
                    "labels": ["test"],
                    "edits": [],
                    "metadata": {"expected_rule_ids": ["test.tab"]},
                },
            ]
            fixture.write_text(
                "".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows),
                encoding="utf-8",
            )
            proc = run_cmd(
                PYTHON,
                "scripts/eval/benchmark_jsonl.py",
                "--input", str(fixture),
                "--checker-bin", str(checker),
                "--mode", "isolated-batch",
                "--enforce-exact-expectations",
                "--output", str(report),
            )
            summary = json.loads(report.read_text(encoding="utf-8"))

        exact = summary["source_exact_rule_expectations"]
        self.assertEqual(exact["fully_matched_records"], 2)
        self.assertEqual(exact["rule_precision"], 1.0)
        self.assertEqual(exact["rule_recall"], 1.0)
        self.assertEqual(exact["by_domain"]["unknown"]["rule_precision"], 1.0)
        self.assertEqual(exact["by_domain"]["unknown"]["rule_recall"], 1.0)
        self.assertEqual(summary["target_diagnostics"], 0)
