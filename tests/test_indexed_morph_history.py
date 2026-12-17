"""Regression: an indexed spelling candidate cannot depend on earlier documents.

python3 -m unittest tests.test_indexed_morph_history builds a tiny *test-only*
RLM2 with both indexes. Set ORTHOS_TEST_PRODUCTION_CACHE to the installed
OpenCorpora morph-cache-v2 file to replay the same checks on the full release.
ORTHOS_LSP_BINARY optionally selects a prebuilt CLI, as in test_orthos_lsp.
"""

from __future__ import annotations

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPELLING = "ru.orthography.cyrillic_lexicon_typo_basic"
SUBSTITUTION = "ru.orthography.cyrillic_single_substitution"

# No misspellings or typo mappings. Both possible collapses of «маррокканец»
# are present in OpenCorpora v2; neither is a *unique* dictionary candidate.
FIXTURE = """\
демократия\tдемократия\tNOUN\tgender=fem|number=sing|case=nom
абстрактно\tабстрактно\tADV\tdegree=pos
ёлочка\tёлочка\tNOUN\tgender=fem|number=sing|case=nom
сервер\tсервер\tNOUN\tgender=masc|number=sing|case=nom
жёлтый\tжёлтый\tADJF\tgender=masc|number=sing|case=nom
марокканец\tмарокканец\tNOUN\tgender=masc|number=sing|case=nom
марроканец\tмарроканец\tNOUN\tgender=masc|number=sing|case=nom
маска\tмаска\tNOUN\tgender=fem|number=sing|case=nom
миска\tмиска\tNOUN\tgender=fem|number=sing|case=nom
"""


PRODUCTION_WORDS = """
    абонемент аэропорт акварель альтернатива атмосфера библиотека благополучие великодушие
    велосипед вертолёт вежливость воспитание восприятие времяпрепровождение география государство
    гражданство демократия доказательство документ доставка дружба животное журналистика
    законодательство заявление здоровье здание знание идеология изобретение инструмент искусство
    история компьютер корабль коридор культура лечение личность математика медицина механизм
    мнение наблюдение университет общество образование обязательство организация ответственность
    парашют переписка поездка победа политика помощь поступление преподаватель профессия проверка
    путешествие работа развитие результат решение свобода самолёт сообщение соглашение
    сотрудничество совесть специалист строительство творчество телефон технология уважение
    удивление улица учебник фотография человек чемпионат экономика электричество энергия явление
""".split()


class IndexedHistoryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        binary = os.environ.get("ORTHOS_LSP_BINARY")
        if not binary:
            subprocess.run(["cargo", "build", "--quiet", "--locked", "--bin", "orthos"], cwd=ROOT, check=True)
            binary = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug/orthos"
        cls.binary = binary

        if "ORTHOS_TEST_PRODUCTION_CACHE" in os.environ:
            cache = Path(os.environ["ORTHOS_TEST_PRODUCTION_CACHE"])
            requirements = ["--require-production", "--require-indexes", "--require-release", "morph-cache-v2"]
        else:
            tmp = tempfile.TemporaryDirectory(prefix="orthos-indexed-history-")
            cls.addClassCleanup(tmp.cleanup)
            source = Path(tmp.name) / "history.tsv"
            source.write_text(FIXTURE, encoding="utf-8")
            cache = source.with_suffix(".bincache")
            subprocess.run([binary, "compile-lexicon", "--input", source, "--output", cache, "--with-indexes"],
                           cwd=ROOT, check=True, timeout=30, stdout=subprocess.DEVNULL)
            requirements = ["--require-indexes"]
        cls.options = ["--no-config", "--profile", "chat", "--morph-lexicon", cache, *requirements]

    def check(self, text, *flags):
        output = subprocess.run([self.binary, "check", *self.options, "--format", "json", *flags],
                                cwd=ROOT, input=text, capture_output=True, encoding="utf-8", timeout=30)
        self.assertEqual(output.returncode, 0, output.stderr)
        return json.loads(output.stdout)

    def stream(self, texts, *flags, reject=None):
        payload = "".join(json.dumps({"version": 1, "id": i, "text": text}, ensure_ascii=False) + "\n"
                          for i, text in enumerate(texts))
        output = subprocess.run([self.binary, "check-jsonl", *self.options, *flags],
                                cwd=ROOT, input=payload, capture_output=True, encoding="utf-8", timeout=30)
        self.assertEqual(output.returncode, 0 if reject is None else 1, output.stderr)
        self.assertNotIn("PrivateMarker", output.stderr)
        self.assertNotIn("PrivateMarker", output.stdout)
        rows = [json.loads(line) for line in output.stdout.splitlines()]
        self.assertEqual([(r["version"], r["id"]) for r in rows], [(1, i) for i in range(len(texts))])
        if reject is not None:
            self.assertEqual(rows[reject]["error"]["code"], "check_failed")
            self.assertIn("--max-cached-morph-forms", rows[reject]["error"]["message"])
        return [row["issues"] for i, row in enumerate(rows) if i != reject]

    def assert_fix(self, issues, typo, correct, prefix="", rule=SPELLING):
        start = len(prefix.encode())
        self.assertEqual([(issue["rule_id"], issue.get("replacement"), issue["span"]) for issue in issues],
                         [(rule, correct, {"start": start, "end": start + len(typo.encode())})])

    def test_cold_warm_reordered_and_evicted_match_one_shot(self):
        # A parity-only assertion would pass if all backends missed the typo.
        # Use positive dictionary probes without relying on the retired
        # repeat heuristic, or permitting an exact-map shortcut.
        probe = ["--rule-id", SUBSTITUTION, "--no-curated-morph-supplement"]
        bad, good = "домократия", "демократия"
        other, canonical = "абстроктно", "абстрактно"
        expected = {bad: self.check(bad, *probe), other: self.check(other, *probe), good: [], canonical: []}
        for texts, flags in (
            ([bad, good, bad], []),
            ([good, bad, canonical, other, bad], []),
            ([other, bad, good, canonical, bad, other], ["--max-cached-morph-forms", "1"]),
        ):
            with self.subTest(texts=texts, flags=flags):
                self.assertEqual(self.stream(texts, *probe, *flags), [expected[text] for text in texts])
        self.assert_fix(expected[bad], bad, good, rule=SUBSTITUTION)
        self.assert_fix(expected[other], other, canonical, rule=SUBSTITUTION)

    def test_request_budget_rejects_only_the_oversized_document(self):
        # Candidate probes are not new input words. The rejected document
        # must neither log its contents nor poison the next correction.
        good, bad = "сервер", "сервр"
        before, after = self.stream([bad, "PrivateMarker " + good, bad], "--no-curated-morph-supplement",
                                    "--max-cached-morph-forms", "1", reject=1)
        self.assertEqual(before, after)
        self.assert_fix(after, bad, good)

    def test_case_yo_fold_utf8_offsets_and_chat_guards(self):
        prefix = "🙂\r\n👩‍💻 "
        cases = [("Сервр", "Сервер"), ("СЕРВР", "СЕРВЕР"),
                 ("Жолтый", "Жёлтый"), ("ЖОЛТЫЙ", "ЖЁЛТЫЙ")]
        texts = [prefix + typo for typo, _ in cases]
        for (bad, good), issues, text in zip(cases, self.stream(texts), texts):
            with self.subTest(text=text):
                self.assertEqual(issues, self.check(text))
                self.assert_fix(issues, bad, good, prefix)
        protected = ["@сервр", "`сервр`", "https://example.org/сервр",
                     "слово «сервр»", "СеРвр"]
        self.assertEqual(self.stream(["сервер", *protected]), [[]] * (1 + len(protected)))
        # The indexed reader must still fold е/ё with no project supplement.
        self.assertEqual(self.stream(["Елочка", "Ёлочка", "Елоччка", "Ёлоччка"],
                                     "--no-curated-morph-supplement"), [[]] * 4)
        probe = ["--rule-id", SUBSTITUTION, "--no-curated-morph-supplement"]
        self.assert_fix(self.check("ёлочга", *probe), "ёлочга", "ёлочка", rule=SUBSTITUTION)

    def test_ambiguous_collapses_never_select_the_first_candidate_seen(self):
        typo = "маррокканец"
        for first, second in (("марокканец", "марроканец"), ("марроканец", "марокканец")):
            with self.subTest(first=first):
                self.assertEqual(self.stream([typo, first, typo, second, typo], "--rule-id", SPELLING), [[]] * 5)

    def test_substitution_rule_checks_all_candidates_without_aliases(self):
        # Isolate this opt-in rule: default chat may know «обстрактно» by
        # another rule. A partial cache must not turn ambiguity into a fix.
        flags = ["--rule-id", SUBSTITUTION, "--no-curated-morph-supplement"]
        first, _, warm, ambiguous, _, after_one, _, after_both = self.stream(
            ["обстрактно", "абстрактно", "обстрактно", "меска", "маска", "меска", "миска", "меска"], *flags)
        self.assertEqual(first, self.check("обстрактно", *flags))
        self.assertEqual(first, warm)
        self.assert_fix(first, "обстрактно", "абстрактно", rule=SUBSTITUTION)
        self.assertEqual(ambiguous, after_one)
        self.assertEqual(ambiguous, after_both)
        self.assertEqual(len(ambiguous), 1)
        self.assertIsNone(ambiguous[0].get("replacement"))
        self.assertTrue({"маска", "миска"}.issubset(ambiguous[0]["proof"]["conflict"]["expected"]))

    @unittest.skipUnless("ORTHOS_TEST_PRODUCTION_CACHE" in os.environ, "requires the full OpenCorpora release")
    def test_production_generated_duplicate_matrix(self):
        # Generate inputs rather than a list of known errors. Even a warmed
        # dictionary containing the shorter word must not license a deletion.
        words = PRODUCTION_WORDS
        typos = []
        for word in words:
            middle = len(word) // 2
            typos.append(word[:middle] + word[middle] + word[middle:])
        expected = dict(zip(typos, words))
        self.assertEqual(len(expected), 88)
        self.assertTrue(expected.keys().isdisjoint(words))
        interleaved = [item for pair in zip(words, typos) for item in pair]
        for scenario, texts, flags in (
            ("cold", typos, []),
            ("warm", words + typos, []),
            ("reversed", typos[::-1] + words[::-1], []),
            ("eviction", interleaved, ["--max-cached-morph-forms", "1"]),
        ):
            with self.subTest(scenario=scenario):
                rows = self.stream(texts, "--no-curated-morph-supplement", "--rule-id", SPELLING, *flags)
                for text, issues in zip(texts, rows):
                    self.assertEqual(issues, [], text)

    @unittest.skipUnless("ORTHOS_TEST_PRODUCTION_CACHE" in os.environ, "requires the full OpenCorpora release")
    def test_production_all_positions_lines_match_reversed_jsonl(self):
        # Repeating either half of an existing double gives the same input.
        variants = {word[:i] + letter + word[i:]: word
                    for word in PRODUCTION_WORDS for i, letter in enumerate(word)}
        self.assertEqual(len(variants), 806)
        # OpenCorpora v2: «компьютерр» is also genitive plural of
        # «компьютерра». A dictionary-only rule must abstain here.
        self.assertEqual(variants["компьютерр"], "компьютер")
        texts = sorted(variants)
        flags = ["--no-curated-morph-supplement", "--rule-id", SPELLING]
        output = subprocess.run(
            [self.binary, "check-lines", *self.options, *flags, "--max-cached-morph-forms", "1",
             "--execution-strategy", "deterministic-parallel"],
            cwd=ROOT, input="\n".join(texts) + "\n", capture_output=True, encoding="utf-8", timeout=30)
        self.assertEqual(output.returncode, 0, output.stderr)
        rows = [json.loads(line) for line in output.stdout.splitlines()]
        self.assertEqual(len(rows), len(texts))
        reversed_rows = self.stream(texts[::-1], *flags)
        for text, issues, other in zip(texts, rows, reversed(reversed_rows)):
            self.assertEqual(issues, other, text)
            self.assertEqual(issues, [], text)
