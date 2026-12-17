"""LSP wire tests: ORTHOS_LSP_BINARY + ORTHOS_TEST_PRODUCTION_CACHE or explicit debug fixture."""

from __future__ import annotations

import asyncio
import io
import json
import os
import runpy
import subprocess
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "integrations/linux/orthos-lsp.py"
LSP = runpy.run_path(str(SCRIPT))
URI = "orthos://note.txt"


def span(line: int, start: int, end: int) -> dict:
    return {"start": {"line": line, "character": start}, "end": {"line": line, "character": end}}


class ConversionTests(unittest.TestCase):
    def test_header_and_document_limits_are_independent(self):
        read = LSP["read_frame"]
        self.assertEqual(read(io.BytesIO(b"content-length: 2\r\n\r\n{}")), b"{}")
        for raw in (b"Content-Length: 3\r\n\r\n{}",
                    b"Content-Length: 1\r\ncontent-length: 2\r\n\r\n{}",
                    b"Content-Length: 999999999\r\n\r\n",
                    b"X: " + b"a" * 9000 + b"\r\n\r\n"):
            with self.assertRaises(ValueError):
                read(io.BytesIO(raw))

    def test_offsets_are_utf16_including_crlf_cr_lf_combining_and_astral(self):
        raw = "я\r\nx\re\u0301\n🙂Я".encode()
        positions = LSP["positions"](raw, {0, 2, 4, 6, 9, 10, 14, 16})
        self.assertEqual(list(map(LSP["point"], positions.values())), [
            (0, 0), (0, 1), (1, 0), (2, 0), (2, 2), (3, 0), (3, 2), (3, 3),
        ])
        for invalid in (-1, 1, 3, 13, 17):
            with self.assertRaises(ValueError):
                LSP["positions"](raw, {invalid})

    def test_zero_width_comma_is_visible_but_does_not_replace_a_character(self):
        issue = {"rule_id": "comma", "message": "Запятая", "severity": "warning",
                 "span": {"start": 6, "end": 6}, "replacement": ","}
        items, fixes = LSP["diagnostics"]("Дом где", [issue])
        self.assertEqual(items[0]["range"], span(0, 2, 3))
        self.assertEqual(fixes[0][2], {"range": span(0, 3, 3), "newText": ","})
        self.assertEqual(LSP["diagnostics"]("Дом где", [{**issue, "replacement": None}])[1], [])

    def test_same_range_stale_diagnostic_cannot_pick_a_different_action(self):
        issue = {"rule_id": "key", "message": "Опечатка", "severity": "warning",
                 "span": {"start": 7, "end": 17}, "replacement": "пишут"}
        current, fixes = LSP["diagnostics"]("они пишкт", [issue])
        previous, _ = LSP["diagnostics"]("она пишкт", [{**issue, "replacement": "пишет"}])
        doc = LSP["Document"](version=2, fixes=fixes)
        params = {"range": span(0, 4, 9), "context": {"diagnostics": previous}}
        self.assertEqual(doc.actions(URI, params), [])
        # Clients can request fixes by cursor only, or include unrelated diagnostics.
        for shown in ([], current, [{**previous[0], "source": "Other"}]):
            params["context"]["diagnostics"] = shown
            [action] = doc.actions(URI, params)
            [edit] = action["edit"]["documentChanges"]
            self.assertEqual(edit["textDocument"]["version"], 2)
            self.assertEqual(edit["edits"], [{"range": params["range"], "newText": "пишут"}])


class OrderingTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        options = SimpleNamespace(binary="unused", morph_lexicon=None, debug_lexicon=None, profile="default",
                                  debounce_ms=0, max_bytes=262144)
        self.server = LSP["Server"](options)

    async def test_slow_obsolete_check_does_not_block_the_newer_version(self):
        entered, cancelled = asyncio.Event(), asyncio.Event()
        published = []

        long = "Старый текст. " * 500

        async def slow(text):
            if text == long:
                entered.set()
                try:
                    await asyncio.Event().wait()
                except asyncio.CancelledError:
                    cancelled.set()
                    raise
            return []

        self.server.check = slow
        self.server.publish = lambda uri, version, items: published.append(version)
        self.server.sync("textDocument/didOpen", {"textDocument": {
            "uri": URI, "version": 1, "text": long,
        }})
        await asyncio.wait_for(entered.wait(), 3)
        self.server.sync("textDocument/didChange", {"textDocument": {"uri": URI, "version": 2},
                                                    "contentChanges": [{"text": long + "!"}]})
        await asyncio.sleep(0.2)
        self.assertFalse(cancelled.is_set(), "normal typing must not restart the dictionary")
        self.server.sync("textDocument/didChange", {"textDocument": {"uri": URI, "version": 3},
                                                    "contentChanges": [{"text": "Новый текст."}]})
        await asyncio.wait_for(asyncio.gather(*self.server.tasks, return_exceptions=True), 3)
        self.assertTrue(cancelled.is_set())
        self.assertEqual(published, [3])

    async def test_close_reopen_same_uri_and_version_drops_inflight_response(self):
        server = self.server
        entered, resume = asyncio.Event(), asyncio.Event()
        published = []

        async def delayed(text):
            if text == "Я незнаю.":
                entered.set()
                await resume.wait()
                return [{"span": {"start": 3, "end": 15}, "severity": "error",
                         "rule_id": "test", "message": "Late result", "replacement": "не знаю"}]
            return []

        server.check = delayed
        server.publish = lambda uri, version, items: published.append(items)
        document = {"uri": URI, "version": 1, "languageId": "text"}
        server.sync("textDocument/didOpen", {"textDocument": {**document, "text": "Я незнаю."}})
        await asyncio.wait_for(entered.wait(), 3)
        server.sync("textDocument/didClose", {"textDocument": {"uri": URI}})
        server.sync("textDocument/didOpen", {"textDocument": {**document, "text": "Я не знаю."}})
        resume.set()
        await asyncio.wait_for(asyncio.gather(*server.tasks), 3)
        self.assertEqual(published, [[], []])
        self.assertEqual(server.docs[URI].fixes, [])


class StdioCase(unittest.IsolatedAsyncioTestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary = os.environ.get("ORTHOS_LSP_BINARY")
        if not cls.binary:
            subprocess.run(["cargo", "build", "--quiet", "--locked", "--bin", "orthos"], cwd=ROOT, check=True)
            cls.binary = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug/orthos"
        cls.lexicon = os.getenv("ORTHOS_LSP_LEXICON") or os.getenv("ORTHOS_TEST_PRODUCTION_CACHE")

    async def start(self, *, versioned=True, binary=None, profile=None, source=None, env=None):
        if source is None:
            source = (("--morph-lexicon", self.lexicon) if self.lexicon else
                      ("--debug-lexicon", ROOT / "data/lexicon/demo_morph.tsv"))
        self.process = await asyncio.create_subprocess_exec(
            sys.executable, str(SCRIPT), "--stdio", "--binary", binary or self.binary,
            *source, "--debounce-ms", "100", "--max-bytes", "128",
            *(["--profile", profile] if profile else []), env=env,
            stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
        )
        self.addAsyncCleanup(self.stop)
        capabilities = {
            "workspace": {"workspaceEdit": {"documentChanges": versioned}},
            "textDocument": {
                "publishDiagnostics": {"versionSupport": True},
                "codeAction": {"codeActionLiteralSupport": {"codeActionKind": {"valueSet": ["quickfix"]}}},
            },
        }
        await self.send("initialize", {"processId": None, "capabilities": capabilities}, 0)
        reply = await self.receive()
        self.assertEqual(reply["id"], 0)
        server = reply["result"]["capabilities"]
        self.assertEqual(server["positionEncoding"], "utf-16")
        self.assertEqual(server["textDocumentSync"], {"openClose": True, "change": 1})
        self.assertEqual("codeActionProvider" in server, versioned)
        await self.send("initialized", {})
        if "--debug-lexicon" in source:
            warning = await self.receive()
            self.assertEqual(warning["method"], "window/showMessage")
            self.assertIn("DEBUG", warning["params"]["message"])

    async def stop(self):
        if self.process.returncode is None:
            self.process.stdin.close()
            await asyncio.wait_for(self.process.wait(), 5)
        self.assertEqual(self.process.returncode, 0, (await self.process.stderr.read()).decode())

    async def send(self, method, params, request_id=None):
        msg = {"jsonrpc": "2.0", "method": method, "params": params}
        if request_id is not None:
            msg["id"] = request_id
        body = json.dumps(msg, ensure_ascii=False).encode()
        header = f"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: {len(body)}\r\n\r\n"
        self.process.stdin.write(header.encode() + body)
        await self.process.stdin.drain()

    async def receive(self):
        stream = self.process.stdout
        header = await asyncio.wait_for(stream.readuntil(b"\r\n\r\n"), 25)
        self.assertTrue(header.startswith(b"Content-Length: "))
        body = await asyncio.wait_for(stream.readexactly(int(header.split(b":")[1])), 3)
        reply = json.loads(body)
        self.assertEqual(reply["jsonrpc"], "2.0")
        return reply

    async def diagnostics(self, version, uri=URI):
        result = await self.receive()
        self.assertEqual(result["method"], "textDocument/publishDiagnostics")
        self.assertEqual((result["params"]["uri"], result["params"]["version"]), (uri, version))
        return result["params"]["diagnostics"]

    async def change(self, version, text):
        await self.send("textDocument/didChange", {
            "textDocument": {"uri": URI, "version": version}, "contentChanges": [{"text": text}],
        })


class StdioTests(StdioCase):
    async def test_chat_by_default_ignores_case_and_period_but_fixes_the_typo(self):
        await self.start()
        text = "если подумать обстрактно"
        target = span(0, len("если подумать "), len(text))
        await self.send("textDocument/didOpen", {"textDocument": {
            "uri": URI, "languageId": "text", "version": 1, "text": text,
        }})
        items = await self.diagnostics(1)
        self.assertEqual([item["range"] for item in items], [target])
        await self.send("textDocument/codeAction", {
            "textDocument": {"uri": URI}, "range": target, "context": {"diagnostics": items},
        }, "typo")
        actions = (await self.receive())["result"]
        self.assertEqual(len(actions), 1)
        self.assertEqual(actions[0]["edit"]["documentChanges"][0]["edits"],
                         [{"range": target, "newText": "абстрактно"}])
        await self.change(2, "если подумать абстрактно")
        self.assertEqual(await self.diagnostics(2), [])
        await self.change(3, "я знаю")
        self.assertEqual(await self.diagnostics(3), [])

    async def check_document_formatting(self, profile):
        await self.start(profile=profile)
        await self.send("textDocument/didOpen", {"textDocument": {
            "uri": URI, "languageId": "text", "version": 1, "text": "я знаю",
        }})
        rules = {item["code"] for item in await self.diagnostics(1)}
        self.assertTrue({"ru.orthography.sentence_initial_capital", "ru.punctuation.sentence_terminal"} <= rules)

    async def test_explicit_default_keeps_document_checks(self):
        await self.check_document_formatting("default")

    async def test_explicit_strict_keeps_document_checks(self):
        await self.check_document_formatting("strict")

    async def test_actual_checker_underlines_changes_and_versioned_edits(self):
        await self.start()
        doc = {"uri": URI, "version": 1, "languageId": "text", "text": "Первая строка.\r\n👨🏾‍🚒 Я незнаю."}
        await self.send("textDocument/didOpen", {"textDocument": doc})
        items = await self.diagnostics(1)
        self.assertEqual(len(items), 1)
        self.assertEqual(items[0]["code"], "ru.orthography.ne_common_confusables")
        self.assertEqual(items[0]["range"], span(1, 10, 16))
        action = {"textDocument": {"uri": URI}, "range": span(1, 12, 12), "context": {"diagnostics": items}}
        await self.send("textDocument/codeAction", action, "fix")
        result = await self.receive()
        self.assertEqual(result["id"], "fix")
        self.assertEqual(result["result"][0]["kind"], "quickfix")
        self.assertEqual(result["result"][0]["edit"], {"documentChanges": [{
            "textDocument": {"uri": URI, "version": 1},
            "edits": [{"range": span(1, 10, 16), "newText": "не знаю"}],
        }]})
        for other in ({"range": span(0, 0, 6)}, {"context": {"only": ["source.fixAll"], "diagnostics": items}}):
            await self.send("textDocument/codeAction", {**action, **other}, "other")
            self.assertEqual((await self.receive())["result"], [])
        await self.change(2, "Я незнаю.")
        await self.change(3, "Я не знаю.")
        await self.change(2, "Я незнаю.")
        await self.send("textDocument/codeAction", action, "stale")
        self.assertEqual((await self.receive())["result"], [])
        self.assertEqual(await self.diagnostics(3), [])
        await self.change(4, "Я незнаю.")
        self.assertEqual((await self.diagnostics(4))[0]["range"], span(0, 2, 8))
        await self.send("textDocument/didClose", {"textDocument": {"uri": URI}})
        self.assertEqual(await self.diagnostics(4), [])
        await self.send("shutdown", None, 10)
        self.assertEqual(await self.receive(), {"jsonrpc": "2.0", "id": 10, "result": None})
        await self.send("exit", None)

    async def test_limit_clears_and_recovers_without_a_workspace_edit_capability(self):
        await self.start(versioned=False)
        doc = {"uri": URI, "version": 1, "languageId": "text", "text": "Я незнаю."}
        await self.send("textDocument/didOpen", {"textDocument": doc})
        self.assertTrue(await self.diagnostics(1))
        await self.change(2, "я" * 65)
        self.assertEqual((await self.receive())["method"], "window/showMessage")
        self.assertEqual(await self.diagnostics(2), [])
        await self.change(3, "я" * 66)
        self.assertEqual(await self.diagnostics(3), [])
        await self.change(4, "Я незнаю.")
        self.assertTrue(await self.diagnostics(4))
        await self.change(5, "")
        self.assertEqual(await self.diagnostics(5), [])

    async def test_missing_binary_does_not_report_clean_text_or_echo_document(self):
        await self.start(binary=str(ROOT / "missing-orthos"))
        text = "Некоторый приватный текст."
        await self.send("textDocument/didOpen", {"textDocument": {
            "uri": URI, "languageId": "text", "version": 1, "text": text,
        }})
        error = await self.receive()
        self.assertEqual(error["method"], "window/showMessage")
        self.assertNotIn(text, error["params"]["message"])
        self.assertEqual(await self.diagnostics(1), [])
        await self.send("workspace/unknown", {}, "unknown")
        self.assertEqual((await self.receive())["error"]["code"], -32601)


if __name__ == "__main__":
    unittest.main()
