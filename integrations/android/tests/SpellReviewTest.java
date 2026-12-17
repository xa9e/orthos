package org.orthos.proofreader;

import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO;

/** Runs on a stock JVM: all Android constants are inlined at compile time. */
public final class SpellReviewTest {
    private static final int TYPO = RESULT_ATTR_LOOKS_LIKE_TYPO;
    private static final int GRAMMAR = RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
    private static final String SPELL = "ru.orthography.test";
    private static final String AGREE = "ru.grammar.test";
    private static final String COMMA = "ru.punctuation.test";

    private static void expect(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }

    public static void main(String[] args) {
        expect(SpellReview.supported("ru_RU", 31) == (TYPO | GRAMMAR), "capability mask");
        expect(SpellReview.supported("ru-KZ", GRAMMAR) == GRAMMAR, "Russian language");
        expect(SpellReview.supported("en_US", TYPO) == 0, "wrong language");
        expect(SpellReview.supported("ru", 0) == 0, "no error flag supported");

        SpellReview.Budget budget = new SpellReview.Budget();
        expect(!budget.take(null) && !budget.take("") && !budget.take("123"), "empty/foreign");
        String full = new String(new char[SpellReview.MAX_SENTENCE]).replace('\0', 'ё');
        expect(!budget.take(full + "я"), "no truncation");
        for (int i = 0; i < 4; i++) expect(budget.take(full), "per-call UTF-16 budget");
        expect(!budget.take("я"), "exhausted UTF-16 budget");
        budget = new SpellReview.Budget();
        for (int i = 0; i < 64; i++) expect(budget.take("Я"), "short batch");
        expect(!budget.take("Я"), "exhausted call budget");

        StringBuilder dense = new StringBuilder();
        while (dense.length() < 2048) dense.append("я ");
        budget = new SpellReview.Budget();
        expect(!budget.take(dense), "pathologically dense fragment");
        expect(!budget.take(dense.subSequence(0, 2 * SpellReview.MAX_WORDS + 1)), "one word too many");
        expect(budget.take(dense.subSequence(0, 2 * SpellReview.MAX_WORDS)), "word boundary accepted");
        expect(budget.take(dense.subSequence(0, 350)), "ordinary editor window");
        StringBuilder paragraph = new StringBuilder();
        while (paragraph.length() < 2048) paragraph.append("если подумать абстрактно, я не знаю ответа ");
        expect(budget.take(paragraph.subSequence(0, 2048)), "normal paragraph at the length limit");

        String text = "🐈 Сабака вошла в подезд.";
        SpellReview r = new SpellReview(text, TYPO | GRAMMAR, 1, false);
        r.add(SPELL, "error", 1, 2, true, "л");
        r.add(SPELL, "error", 0, 1, true, "л");
        r.add(SPELL, "error", -1, 3, true, "л");
        r.add(SPELL, "error", 3, Integer.MAX_VALUE, true, "л");
        r.add(SPELL, "warning", 10, 9, true, "л");
        r.add(SPELL, "info", 3, 9, true, "л");
        r.add("ru.style.test", "warning", 3, 9, true, "л");
        expect(r.marks.isEmpty(), "invalid, speculative or split-surrogate range");
        r.add(SPELL, "warning", 3, 9, true, "Собака");
        r.add(SPELL, "error", 3, 9, true, "дубликат");
        r.add(AGREE, "warning", 4, 10, false, "пересечение");
        r.add(SPELL, "error", 18, 24, false, "подъезд");
        expect(r.marks.size() == 2, "one result per target, not one per sentence");
        SpellReview.Mark first = r.marks.get(0);
        expect("Сабака".equals(text.substring(first.start, first.end))
                && "Собака".equals(first.options[0]) && first.attributes == TYPO, "correct slot");
        expect(r.marks.get(1).options.length == 0, "unverified replacement");
        r.clearPrevious(3, 9);
        r.clearPrevious(10, 15);
        expect(r.marks.size() == 3 && r.marks.get(2).attributes == 0, "clear only stale range");

        SpellReview single = new SpellReview(text, TYPO, 3, true);
        single.add(SPELL, "error", 3, 9, true, "Собака");
        expect(single.marks.isEmpty(), "word API must not replace the entire input with one word");
        SpellReview legacy = new SpellReview("Они пришёл", TYPO, 0, false);
        legacy.add(AGREE, "warning", 0, 10, true, "Они пришли");
        expect(legacy.marks.get(0).attributes == TYPO && legacy.marks.get(0).options.length == 0,
                "legacy editor, zero suggestions requested");

        for (int limit : new int[]{0, 1, 2, 5}) {
            SpellReview tie = new SpellReview("наьираемого", TYPO, limit, true);
            tie.add(SPELL, "info", 0, 11, false, null, new String[]{"набираемого", "натираемого"});
            expect(tie.marks.size() == 1 && tie.marks.get(0).attributes == TYPO
                    && tie.marks.get(0).options.length == (limit < 2 ? 0 : 2),
                    "one target; never select one of two equally valid options");
        }

        String gap = "Новый сервер который работает";
        for (int end : new int[] {12, 13}) {
            SpellReview p = new SpellReview(gap, GRAMMAR, 1, false);
            p.add(COMMA, "warning", 12, end, true, end == 12 ? "," : ", ");
            SpellReview.Mark mark = p.marks.get(0);
            String fixed = gap.substring(0, mark.start) + mark.options[0] + gap.substring(mark.end);
            expect(mark.start == 6 && mark.attributes == GRAMMAR
                    && "Новый сервер, который работает".equals(fixed), "exact gap edit");
        }
        SpellReview bounded = new SpellReview(full, TYPO, 3, false);
        for (int i = 0; i < 100; i++) bounded.add(SPELL, "error", i, i + 1, true, "я");
        expect(bounded.marks.size() == SpellReview.MAX_MARKS, "bounded result");
        System.out.println("SpellReview: JVM tests passed");
    }
}
