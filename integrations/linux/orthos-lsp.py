#!/usr/bin/env python3
"""Orthos over LSP/stdio. Python 3.9+, no packages or network required."""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import sys
from contextlib import suppress
from dataclasses import dataclass, field
from operator import itemgetter
from pathlib import Path
from shlex import quote

MAX_FRAME = 16 * 1024 * 1024
SEVERITY = {"error": 1, "warning": 2, "info": 3}
point = itemgetter("line", "character")


def encode(value: dict) -> bytes:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode("utf-8")


def read_frame(stream) -> bytes | None:
    length, budget = None, 8192
    while line := stream.readline(budget + 1):
        budget -= len(line)
        if budget < 0:
            raise ValueError("LSP headers too long")
        if line in (b"\r\n", b"\n"):
            break
        key, value = line.split(b":", 1)
        if key.lower() == b"content-length":
            if length is not None or not value.strip().isdigit():
                raise ValueError("Invalid Content-Length")
            length = int(value)
    else:
        return None
    if length is None or not 0 < length <= MAX_FRAME:
        raise ValueError("Missing or excessive Content-Length")
    data = stream.read(length)
    if len(data) != length:
        raise ValueError("Truncated message")
    return data


def send(**message) -> None:
    data = encode({"jsonrpc": "2.0", **message})
    sys.stdout.buffer.write(f"Content-Length: {len(data)}\r\n\r\n".encode("ascii") + data)
    sys.stdout.buffer.flush()


def positions(raw: bytes, offsets: set[int]) -> dict:
    """Map only the span endpoints, in one pass, without normalizing source bytes."""
    result, previous, line, column = {}, 0, 0, 0
    for offset in sorted(offsets):
        if not 0 <= offset <= len(raw) or raw[offset - 1:offset + 1] == b"\r\n":
            raise ValueError("Invalid byte offset")
        part = raw[previous:offset].decode("utf-8").replace("\r\n", "\n").replace("\r", "\n")
        line += part.count("\n")
        tail = part.rsplit("\n", 1)[-1]
        column = (0 if "\n" in part else column) + len(tail.encode("utf-16-le")) // 2
        result[offset] = {"line": line, "character": column}
        previous = offset
    return result


def diagnostics(text: str, issues: list) -> tuple[list, list]:
    raw = text.encode("utf-8")
    spans = []
    for issue in issues:
        start, end = issue["span"]["start"], issue["span"]["end"]
        if not 0 <= start <= end <= len(raw):
            raise ValueError("Invalid Orthos span")
        # Underline the previous character for insertions; keep the actual edit zero-width.
        visible = start
        if start == end and start and raw[start - 1] not in b"\r\n":
            visible -= 1
            while visible and raw[visible] & 0xC0 == 0x80:
                visible -= 1
        spans.append((visible, start, end))
    pos = positions(raw, {i for span in spans for i in span})
    items, fixes = [], []
    for issue, (visible, start, end) in zip(issues, spans):
        item = {"source": "Orthos", "code": issue["rule_id"], "severity": SEVERITY[issue["severity"]],
                "message": issue["message"], "range": {"start": pos[visible], "end": pos[end]}}
        items.append(item)
        primary = issue.get("replacement")
        proof = issue.get("proof") or {}
        conflict = proof.get("conflict") or {}
        choices = (conflict.get("expected")
                   if proof.get("kind") == "lexical_conflict"
                   and conflict.get("kind") == "keyboard_neighbor_choices"
                   and conflict.get("span") == issue.get("span")
                   else None)
        if isinstance(primary, str):
            # Single legacy suggestions keep their existing presentation.
            options = [primary] if not choices else []
        elif (isinstance(choices, list) and len(choices) == 2 and start < end
              and all(isinstance(choice, str) and choice and "\n" not in choice and "\r" not in choice
                      and choice.encode("utf-8") != raw[start:end] for choice in choices)
              and choices[0] != choices[1]):
            options = choices
            item["message"] += " " + " / ".join(f"«{choice}»" for choice in options)
        else:
            options = []
        for replacement in options:
            if replacement.encode("utf-8") == raw[start:end]:
                continue
            preview = replacement.replace("\n", "↵").replace("\r", "").replace("\t", "⇥")
            preview = preview[:59] + "…" if len(preview) > 60 else preview
            title = f"Заменить на «{preview}»" if start != end else f"Вставить «{preview}»"
            title = {"": "Удалить лишнее", " ": "Оставить один пробел"}.get(replacement, title)
            if isinstance(primary, str):
                item["message"] += f" {title}"
            edit = {"range": {"start": pos[start], "end": pos[end]}, "newText": replacement}
            fixes.append((item, title, edit))
    return items, fixes


@dataclass
class Document:
    version: int
    pending: asyncio.Task | None = None
    fixes: list = field(default_factory=list)
    skipped: bool = False

    def actions(self, uri: str, params: dict) -> list:
        context = params.get("context", {})
        only = context.get("only")
        if only is not None and "quickfix" not in only:
            return []

        # An editor can still show the previous diagnostic after a context
        # edit. The same word/range may now have a *different* correction.
        # Only narrow down current fixes; never build edits from client data.
        def key(diagnostic):
            area = diagnostic["range"]
            return (point(area["start"]), point(area["end"]), diagnostic["code"], diagnostic["message"])

        shown = {key(d) for d in context.get("diagnostics", [])
                 if d.get("source") == "Orthos" and "code" in d}
        start, end = point(params["range"]["start"]), point(params["range"]["end"])
        result = []
        for item, title, edit in self.fixes:
            if shown and key(item) not in shown:
                continue
            left, right = point(item["range"]["start"]), point(item["range"]["end"])
            if not (left <= start <= right if start == end else left < end and start < right):
                continue
            change = {"textDocument": {"uri": uri, "version": self.version}, "edits": [edit]}
            result.append({"title": f"Orthos: {title}", "kind": "quickfix",
                           "diagnostics": [item], "edit": {"documentChanges": [change]}})
        return result


class Server:
    def __init__(self, options):
        self.options = options
        self.docs: dict[str, Document] = {}
        self.tasks = set()
        self.initialized = self.shutdown = self.can_fix = self.warned = False
        self.command = [options.binary, "check-jsonl", "--no-config", "--profile", options.profile]
        self.command += (["--morph-lexicon", options.debug_lexicon] if options.debug_lexicon
                         else ["--require-production", "--require-indexes"])
        self.stream = dict(stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, limit=MAX_FRAME,
                           env=dict(os.environ, ORTHOS_MORPH_CACHE=options.morph_lexicon) if options.morph_lexicon else None)
        self.process, self.serial, self.active = None, 0, None
        self.lock = asyncio.Lock()

    async def check(self, text: str) -> list:
        if self.process is None or self.process.returncode is not None:
            self.process = await asyncio.create_subprocess_exec(*self.command, **self.stream)
        self.serial += 1
        self.process.stdin.write(encode({"version": 1, "id": self.serial, "text": text}) + b"\n")
        await self.process.stdin.drain()
        reply = json.loads(await self.process.stdout.readline())
        if (not isinstance(reply, dict) or reply.get("version") != 1
                or reply.get("id") != self.serial or not isinstance(reply.get("issues"), list)):
            raise ValueError("Invalid Orthos response")
        return reply["issues"]

    async def stop(self) -> None:
        process, self.process = self.process, None
        if process is not None and process.returncode is None:
            with suppress(ProcessLookupError):
                process.kill()
            await process.communicate()

    @staticmethod
    def publish(uri: str, version: int, items: list) -> None:
        send(method="textDocument/publishDiagnostics", params=dict(uri=uri, version=version, diagnostics=items))

    async def lint(self, uri: str, doc: Document, text: str) -> None:
        await asyncio.sleep(self.options.debounce_ms / 1000)
        async with self.lock:
            self.active, doc.pending = (uri, len(text), doc.pending), None
            try:
                items, fixes = diagnostics(text, await asyncio.wait_for(self.check(text), timeout=20))
                self.warned = False
            except asyncio.CancelledError:
                await self.stop()  # An interrupted stream is no longer synchronized.
                raise
            except (OSError, asyncio.TimeoutError, ValueError, TypeError, KeyError, RecursionError) as error:
                await self.stop()
                if self.docs.get(uri) is doc and not self.warned:
                    reason = ("Тайм-аут 20 с. Сократите текст." if isinstance(error, asyncio.TimeoutError)
                              else "Проверка недоступна. Проверьте --binary и ORTHOS_MORPH_CACHE. "
                                   f"OpenCorpora с индексами: {quote(self.options.binary)} morph-install")
                    send(method="window/showMessage", params={"type": 2, "message": "Orthos: " + reason})
                    self.warned = True
                items, fixes = [], []
            finally:
                self.active = None
            if self.docs.get(uri) is doc:
                doc.fixes = fixes
                self.publish(uri, doc.version, items)

    def sync(self, method: str, params: dict) -> None:
        source = params["textDocument"]
        uri, version = source["uri"], source.get("version")
        old = self.docs.get(uri)
        if method == "textDocument/didChange":
            if not old or version <= old.version or not params["contentChanges"]:
                return
            source = params["contentChanges"][-1]
        if old and old.pending:
            old.pending.cancel()
        closing = method == "textDocument/didClose"
        if self.active and self.active[0] == uri:
            _, size, task = self.active
            # Drain normal edits. Only preempt on close or a large cut.
            if closing or (size >= 4096 and 2 * len(source["text"]) <= size):
                asyncio.get_running_loop().call_later(0.1, task.cancel)
                self.active = None
        if closing:
            if self.docs.pop(uri, None):
                self.publish(uri, old.version, [])
            return
        doc = self.docs[uri] = Document(version)
        text = source["text"]
        doc.skipped = "range" in source or len(text.encode("utf-8")) > self.options.max_bytes
        if doc.skipped and (not old or not old.skipped):
            reason = ("нужен полный текст документа" if "range" in source
                      else f"превышен лимит {self.options.max_bytes} байт")
            send(method="window/showMessage", params={"type": 2, "message": f"Orthos: {reason}."})
        if doc.skipped or not text.strip():
            self.publish(uri, version, [])
        else:
            task = doc.pending = asyncio.create_task(self.lint(uri, doc, text))
            self.tasks.add(task)
            task.add_done_callback(self.tasks.discard)

    def dispatch(self, message: dict) -> None:
        method, params, request_id = message["method"], message.get("params") or {}, message.get("id")
        if method == "initialize" and not self.initialized:
            client = params.get("capabilities", {})
            support = client.get("textDocument", {}).get("codeAction", {})
            edits = client.get("workspace", {}).get("workspaceEdit", {})
            self.can_fix = bool(edits.get("documentChanges") and "codeActionLiteralSupport" in support)
            capabilities = {"positionEncoding": "utf-16", "textDocumentSync": {"openClose": True, "change": 1}}
            if self.can_fix:
                capabilities["codeActionProvider"] = {"codeActionKinds": ["quickfix"]}
            self.initialized = True
            send(id=request_id, result={"capabilities": capabilities, "serverInfo": {"name": "Orthos"}})
        elif not self.initialized or self.shutdown:
            if "id" in message:
                code = -32600 if self.shutdown else -32002
                send(id=request_id, error={"code": code, "message": "Server not active"})
        elif method == "initialized" and self.options.debug_lexicon:
            send(method="window/showMessage", params={"type": 2, "message": "Orthos: DEBUG, тестовый словарь."})
        elif method == "shutdown":
            self.shutdown = True
            self.docs.clear()
            send(id=request_id, result=None)
        elif method in ("textDocument/didOpen", "textDocument/didChange", "textDocument/didClose"):
            self.sync(method, params)
        elif method == "textDocument/codeAction":
            uri = params["textDocument"]["uri"]
            doc = self.docs.get(uri)
            send(id=request_id, result=doc.actions(uri, params) if self.can_fix and doc else [])
        elif "id" in message:
            send(id=request_id, error={"code": -32601, "message": "Method not found"})

    async def run(self) -> int:
        try:
            while frame := await asyncio.to_thread(read_frame, sys.stdin.buffer):
                try:
                    message = json.loads(frame)
                except (ValueError, RecursionError):
                    send(id=None, error={"code": -32700, "message": "Parse error"})
                    continue
                if not isinstance(message, dict) or not isinstance(message.get("method"), str):
                    send(id=None, error={"code": -32600, "message": "Invalid Request"})
                    continue
                if message["method"] == "exit":
                    return 0 if self.shutdown else 1
                try:
                    self.dispatch(message)
                except (ValueError, KeyError, TypeError, AttributeError):
                    if "id" in message:
                        send(id=message["id"], error={"code": -32602, "message": "Invalid params"})
            return 0
        except (ValueError, BrokenPipeError):
            return 1
        finally:
            for task in self.tasks:
                task.cancel()
            await asyncio.gather(*self.tasks, return_exceptions=True)
            await self.stop()


async def main() -> int:
    sibling = Path(__file__).resolve().with_name("orthos")
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--stdio", action="store_true", help="use stdio (default)")
    parser.add_argument("--binary", default=str(sibling) if sibling.is_file() else "orthos")
    parser.add_argument("--profile", choices=["chat", "default", "strict"], default="chat", help="default: chat")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--morph-lexicon", help="full indexed OpenCorpora cache (.bincache)")
    source.add_argument("--debug-lexicon", help="test fixture only; bypass production checks")
    parser.add_argument("--debounce-ms", type=int, default=180, help="pause before checking (default 180)")
    parser.add_argument("--max-bytes", type=int, default=262144, help="UTF-8 document limit (default 256 KiB)")
    options = parser.parse_args()
    # 512 KiB even at 6x expansion for JSON escapes fits the 4 MiB JSONL limit.
    if not 0 <= options.debounce_ms <= 10000 or not 1 <= options.max_bytes <= 524288:
        parser.error("expected 0..10000 for --debounce-ms and 1..524288 for --max-bytes")
    return await Server(options).run()


if __name__ == "__main__":
    raise SystemExit(asyncio.run(main()))
