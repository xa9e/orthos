"""Desktop release checks, including the actual long-lived indexed JSONL worker."""

import asyncio
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .test_orthos_lsp import ROOT, URI, StdioCase, span
else:
    from test_orthos_lsp import ROOT, URI, StdioCase, span


class ProductionLspTests(StdioCase):
    async def open_document(self, text):
        await self.send("textDocument/didOpen", {"textDocument": {
            "uri": URI, "languageId": "text", "version": 1, "text": text,
        }})

    async def assert_unavailable(self):
        text = "приватный текст: я незнаю"
        await self.open_document(text)
        reply = await self.receive()
        self.assertEqual(reply["method"], "window/showMessage")
        message = reply["params"]["message"]
        self.assertIn("OpenCorpora", message)
        self.assertIn("morph-install", message)
        self.assertNotIn(text, message)
        self.assertEqual(await self.diagnostics(1), [])
        # Do not spam the client or silently re-enable the demo on the next key.
        await self.change(2, text + "!")
        self.assertEqual(await self.diagnostics(2), [])

    async def test_no_dictionary_does_not_offer_embedded_replacements(self):
        with tempfile.TemporaryDirectory() as tmp:
            missing = os.path.join(tmp, "opencorpora.bincache")
            await self.start(source=(), env=dict(os.environ, ORTHOS_MORPH_CACHE=missing))
            await self.assert_unavailable()
            self.assertEqual(os.listdir(tmp), [])

    async def test_explicit_demo_rejected_outside_debug(self):
        await self.start(source=("--morph-lexicon", ROOT / "data/lexicon/demo_morph.tsv"))
        await self.assert_unavailable()

    async def test_explicit_indexed_demo_cannot_bypass_production_policy(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp) / "opencorpora.bincache"
            await asyncio.to_thread(subprocess.run, [
                self.binary, "compile-lexicon", "--input", ROOT / "data/lexicon/demo_morph.tsv",
                "--output", cache, "--with-indexes",
            ], check=True, capture_output=True)
            # A leftover version marker and two valid indexes don't prove vocabulary size.
            Path(str(cache) + ".version").write_text("morph-cache-v2\n")
            await self.start(source=("--morph-lexicon", cache))
            await self.assert_unavailable()

    async def test_debug_must_be_explicit_and_visible(self):
        await self.start(source=("--debug-lexicon", ROOT / "data/lexicon/demo_morph.tsv"))
        await self.open_document("я незнаю")
        self.assertTrue(await self.diagnostics(1))

    def full_cache(self):
        if not self.lexicon:
            self.skipTest("set ORTHOS_TEST_PRODUCTION_CACHE to indexed OpenCorpora")
        return Path(self.lexicon).resolve(strict=True)

    async def test_missing_index_reports_error_then_recovers_without_restart(self):
        source = self.full_cache()
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp) / source.name
            cache.symlink_to(source)
            Path(str(cache) + ".idx").symlink_to(str(source) + ".idx")
            await self.start(source=(), env=dict(os.environ, ORTHOS_MORPH_CACHE=str(cache)))
            await self.assert_unavailable()
            Path(str(cache) + ".lidx").symlink_to(str(source) + ".lidx")
            await self.change(3, "я незнаю")
            self.assertTrue(await self.diagnostics(3))

    async def assert_manual_fix(self, version, target, replacement):
        items = await self.diagnostics(version)
        self.assertEqual([item["range"] for item in items], [target])
        await self.send("textDocument/codeAction", {
            "textDocument": {"uri": URI}, "range": target, "context": {"diagnostics": items},
        }, version)
        reply = await self.receive()
        self.assertEqual(reply["id"], version)
        self.assertEqual(len(reply["result"]), 1)
        action = reply["result"][0]
        self.assertEqual(action["kind"], "quickfix")
        self.assertNotIn("command", action)
        self.assertNotIn("isPreferred", action)
        self.assertEqual(action["edit"]["documentChanges"], [{
            "textDocument": {"uri": URI, "version": version},
            "edits": [{"range": target, "newText": replacement}],
        }])
        return items

    async def test_indexed_correction_is_independent_of_previous_text(self):
        await self.start(source=(), env=dict(os.environ, ORTHOS_MORPH_CACHE=str(self.full_cache())))
        await self.open_document("🙂 Докумнеты")
        await self.assert_manual_fix(1, span(0, 3, 12), "Документы")
        await self.change(2, "документы")
        self.assertEqual(await self.diagnostics(2), [])
        await self.change(3, "🙂 Докумнеты")
        await self.assert_manual_fix(3, span(0, 3, 12), "Документы")

    async def test_repeats_do_not_become_actions_after_index_warmup(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        await self.open_document("🙂 Демократтия")
        self.assertEqual(await self.diagnostics(1), [])
        await self.change(2, "демократия")
        self.assertEqual(await self.diagnostics(2), [])
        await self.change(3, "🙂 Демократтия")
        self.assertEqual(await self.diagnostics(3), [])

        # Only the independent dictionary entry has a manual action, not
        # the expressive repeat. A source-wide request must not accept it.
        await self.change(4, "🙂 спасиибо, колличество")
        target = span(0, 13, 24)
        items = await self.assert_manual_fix(4, target, "количество")
        await self.send("textDocument/codeAction", {
            "textDocument": {"uri": URI}, "range": target,
            "context": {"diagnostics": items, "only": ["source.fixAll"]},
        }, "reject")
        self.assertEqual((await self.receive())["result"], [])
        await self.change(5, "🙂 спасиибо, количество")
        self.assertEqual(await self.diagnostics(5), [])

    async def test_one_edit_typos_have_versioned_source_widths(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        prefix = "текст\r\n🧑‍💻 "
        for i, (wrong, right) in enumerate((
            ("отделние", "отделение"), ("докуимент", "документ"), ("ворпос", "вопрос"),
        )):
            version = i * 2 + 1
            if i == 0:
                await self.open_document(prefix + wrong)
            else:
                await self.change(version, prefix + wrong)
            # Use the source word's UTF-16 length, even if the replacement
            # inserts or deletes a letter. The emoji plus space is six units.
            await self.assert_manual_fix(version, span(1, 6, 6 + len(wrong)), right)
            await self.change(version + 1, prefix + right)
            self.assertEqual(await self.diagnostics(version + 1), [])

    async def test_review_only_combined_error_is_a_manual_code_action(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        await self.open_document("ты неотвечаеш на звонки")
        await self.assert_manual_fix(1, span(0, 3, 13), "не отвечаешь")
        await self.change(2, "ты не отвечаешь на звонки")
        self.assertEqual(await self.diagnostics(2), [])


    async def test_government_is_a_targeted_manual_action_in_chat(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        await self.open_document("🙂 вопреки прогноза всё сработало")
        await self.assert_manual_fix(1, span(0, 11, 19), "прогнозу")
        await self.change(2, "🙂 вопреки прогнозу всё сработало")
        self.assertEqual(await self.diagnostics(2), [])
        await self.change(3, "вы это видели")
        self.assertEqual(await self.diagnostics(3), [])

    async def test_contextual_grammar_is_a_manual_edit_not_a_fix_all(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        for index, (text, wrong, right) in enumerate((
            ("🙂 Мы обсудили о поездке.", "о поездке", "поездку"),
            ("🙂 Это проект, которому мы гордимся.", "которому", "которым"),
            ("Задание выполненно вовремя.", "выполненно", "выполнено"),
            ("🙂 Редактор открыл новую статью, который мы вчера подготовили для журнала.", "который", "которую"),
            ("🙂 Я хочу, что бы ты пришёл.", "что бы", "чтобы"),
            ("Чтобы ты ни выбрал, я тебя поддержу.", "Чтобы", "Что бы"),
        )):
            version = 2 * index + 1
            if index == 0:
                await self.open_document(text)
            else:
                await self.change(version, text)
            start = len(text[:text.index(wrong)].encode("utf-16-le")) // 2
            target = span(0, start, start + len(wrong))
            items = await self.assert_manual_fix(version, target, right)
            await self.send("textDocument/codeAction", {
                "textDocument": {"uri": URI}, "range": target,
                "context": {"diagnostics": items, "only": ["source.fixAll"]},
            }, "bulk")
            self.assertEqual((await self.receive())["result"], [])
            await self.change(version + 1, text.replace(wrong, right))
            self.assertEqual(await self.diagnostics(version + 1), [])

    async def test_particle_boundary_offers_a_single_versioned_edit(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        await self.open_document("🙂 он ответилбы раньше")
        await self.assert_manual_fix(1, span(0, 6, 15), "ответил бы")
        await self.change(2, "🙂 он ответил бы раньше")
        self.assertEqual(await self.diagnostics(2), [])


    async def test_nearby_key_action_is_local_and_versioned_after_zwj_emoji(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        await self.open_document("маркер\r\n🧑‍💻 новая прлграмма работает")
        await self.assert_manual_fix(1, span(1, 12, 21), "программа")
        await self.change(2, "маркер\r\n🧑‍💻 новая программа работает")
        self.assertEqual(await self.diagnostics(2), [])
        await self.change(3, "прлграмма")
        await self.assert_manual_fix(3, span(0, 0, 9), "программа")


    async def test_context_changes_only_the_versioned_verb_suggestion(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        await self.open_document("🙂 он пишкт")
        await self.assert_manual_fix(1, span(0, 6, 11), "пишет")
        target = span(0, 7, 12)
        await self.change(2, "🙂 они пишкт")
        previous = await self.assert_manual_fix(2, target, "пишут")
        await self.change(3, "🙂 она пишкт")
        current = await self.assert_manual_fix(3, target, "пишет")
        # The old diagnostic still addresses the exact same UTF-16 range.
        for context in ({"diagnostics": previous}, {"diagnostics": current, "only": ["source.fixAll"]}):
            await self.send("textDocument/codeAction", {
                "textDocument": {"uri": URI}, "range": target, "context": context,
            }, "reject")
            self.assertEqual((await self.receive())["result"], [])
        await self.change(4, "🙂 она пишет")
        self.assertEqual(await self.diagnostics(4), [])
        await self.change(5, "пишкт")
        self.assertEqual(await self.diagnostics(5), [])

    async def test_keyboard_options_are_one_diagnostic_with_two_separate_actions(self):
        await self.start(source=("--morph-lexicon", self.full_cache()))
        await self.open_document("🙂 проверка наьираемого текста")
        target = span(0, 12, 23)
        [issue] = await self.diagnostics(1)
        self.assertEqual(issue["range"], target)
        self.assertIn("набираемого", issue["message"])
        self.assertIn("натираемого", issue["message"])
        await self.send("textDocument/codeAction", {
            "textDocument": {"uri": URI}, "range": target,
            "context": {"diagnostics": [issue]},
        }, 81)
        reply = await self.receive()
        self.assertEqual(reply["id"], 81)
        actions = reply["result"]
        self.assertEqual(len(actions), 2)
        edits = []
        for action in actions:
            self.assertNotIn("isPreferred", action)
            [change] = action["edit"]["documentChanges"]
            self.assertEqual(change["textDocument"], {"uri": URI, "version": 1})
            [edit] = change["edits"]
            self.assertEqual(edit["range"], target)
            edits.append(edit["newText"])
        self.assertCountEqual(edits, ["набираемого", "натираемого"])
        await self.change(2, "🙂 проверка набираемого текста")
        self.assertEqual(await self.diagnostics(2), [])


if __name__ == "__main__":
    unittest.main()
