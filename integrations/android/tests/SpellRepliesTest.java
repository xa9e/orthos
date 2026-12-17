package org.orthos.proofreader;

import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO;

import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SuggestionsInfo;

import org.json.JSONException;
import org.json.JSONObject;

/** Host JNI + Android framework data classes. No emulated device, Binder or keyboard. */
public final class SpellRepliesTest {
    private static final int TYPO = RESULT_ATTR_LOOKS_LIKE_TYPO;
    private static final int GRAMMAR = RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;

    private static void expect(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }

    private static OrthosSpellCheckerService.Reply reply(String text, int limit, boolean word) {
        return new OrthosSpellCheckerService.Reply(-19, 42,
                OrthosSpellCheckerService.check(text, TYPO | GRAMMAR, limit, word, new SpellReview.Budget()));
    }

    private static void check(SentenceSuggestionsInfo sentence, int slot, int offset, int length,
                              int attributes, String option) {
        SuggestionsInfo info = sentence.getSuggestionsInfoAt(slot);
        expect(info.getCookie() == -19 && info.getSequence() == 42, "lost request identity");
        expect(sentence.getOffsetAt(slot) == offset && sentence.getLengthAt(slot) == length,
                "incorrect UTF-16 range");
        expect(info.getSuggestionsAttributes() == attributes, "incorrect underline attribute");
        expect(option == null ? info.getSuggestionsCount() == 0
                : info.getSuggestionsCount() == 1 && option.equals(info.getSuggestionAt(0)),
                "incorrect suggestion");
    }

    private static void reviewed(String source, String wrong, String right, int attribute) {
        int position = source.indexOf(wrong);
        expect(position >= 0, "missing fixture span");
        SentenceSuggestionsInfo shown = reply(source, 1, false).sentence();
        expect(shown.getSuggestionsCount() == 1, "one span for " + source);
        check(shown, 0, position, wrong.length(), attribute, right);
        check(reply(source, 0, false).sentence(), 0, position, wrong.length(), attribute, null);
        // Simulate Android replacing the exact advertised range after a tap.
        int begin = shown.getOffsetAt(0);
        int end = begin + shown.getLengthAt(0);
        String next = source.substring(0, begin)
                + shown.getSuggestionsInfoAt(0).getSuggestionAt(0) + source.substring(end);
        expect(next.equals(source.replace(wrong, right)), "tap changed surrounding text");
        check(reply(next, 1, false).sentence(), 0, 0, 0, 0, null);
    }

    private static void reviewOnly(String text, String wrong, String right, int flag)
            throws JSONException {
        reviewed(text, wrong, right, flag);
        expect(!Review.check(text, Review.Mode.CHAT).canFix, "bulk preview for " + text);
        JSONObject result = new JSONObject(NativeProofreader.fixFragment(text));
        expect(result.getBoolean("ok") && result.getInt("applied") == 0
                && text.equals(result.getString("text")), "silent change in " + text);
    }

    public static void main(String[] args) throws JSONException {
        check(reply("незнаю", 1, false).sentence(), 0, 0, 0, 0, null);
        if (!NativeProofreader.openDictionary(System.getenv("ORTHOS_MORPH_CACHE"))) {
            throw new AssertionError("Set ORTHOS_MORPH_CACHE to the full v2 opencorpora.bincache");
        }
        SentenceSuggestionsInfo first = reply("🐈 Сабака вошла в подезд.", 1, false).sentence();
        expect(first.getSuggestionsCount() == 2, "two independent errors");
        check(first, 0, 3, 6, TYPO, "Собака");
        check(first, 1, 18, 6, TYPO, "подъезд");
        check(reply("Я незнаю ответа.", 1, false).sentence(), 0, 2, 6, TYPO, "не знаю");
        check(reply("Я незнаю ответа.", 0, false).sentence(), 0, 2, 6, TYPO, null);
        String sample = "😀 если подумать обстрактно";
        SentenceSuggestionsInfo casual = reply(sample, 1, false).sentence();
        expect(casual.getSuggestionsCount() == 1, "no document casing or punctuation");
        check(casual, 0, sample.indexOf("обстрактно"), "обстрактно".length(), TYPO, "абстрактно");
        check(reply("обстрактно", 1, true).sentence(), 0, 0, "обстрактно".length(), TYPO, "абстрактно");
        check(reply("Девочка пришёл", 1, false).sentence(), 0, 0, 14, GRAMMAR, "Девочка пришла");
        check(reply("Друзья позвал его.", 5, false).sentence(), 0, 0, 13, GRAMMAR, "Друзья позвали");
        OrthosSpellCheckerService.Reply legacy = new OrthosSpellCheckerService.Reply(-19, 42,
                OrthosSpellCheckerService.check("Девочка пришёл", TYPO, 1, false, new SpellReview.Budget()));
        check(legacy.sentence(), 0, 0, 14, TYPO, "Девочка пришла");
        for (String text : new String[]{"спасиибо", "супеер", "демократтия", "классс", "класс"}) {
            check(reply(text, 5, false).sentence(), 0, 0, 0, 0, null);
            SuggestionsInfo word = reply(text, 5, true).word();
            expect(word.getSuggestionsAttributes() == 0 && word.getSuggestionsCount() == 0,
                    "a repeated letter alone must not trigger an edit: " + text);
        }
        reviewed("🧑‍💻 спасиибо, колличество", "колличество", "количество", TYPO);
        for (String[] pair : new String[][]{
                {"отделние", "отделение"}, {"докуимент", "документ"}, {"ворпос", "вопрос"}}) {
            reviewed("🧑‍💻 " + pair[0], pair[0], pair[1], TYPO);
            SuggestionsInfo word = reply(pair[0], 1, true).word();
            expect(word.getSuggestionsAttributes() == TYPO && word.getSuggestionsCount() == 1
                    && pair[1].equals(word.getSuggestionAt(0)), "word review for " + pair[0]);
        }
        reviewed("🙂 ты неотвечаеш", "неотвечаеш", "не отвечаешь", TYPO);
        reviewed("👋 я отослал докумнеты", "докумнеты", "документы", TYPO);
        reviewed("это олгоритм", "олгоритм", "алгоритм", TYPO);
        reviewed("🧑‍💻 новая прлграмма работает", "прлграмма", "программа", TYPO);
        reviewed("📲 новая клавратура работает", "клавратура", "клавиатура", TYPO);
        reviewed("🙂 он пишкт", "пишкт", "пишет", TYPO);
        reviewed("🙂 они пишкт", "пишкт", "пишут", TYPO);
        check(reply("пишкт", 5, true).sentence(), 0, 0, 0, 0, null);
        String repeated = "🙂 он пишкт, они пишкт";
        SentenceSuggestionsInfo contextual = reply(repeated, 5, false).sentence();
        expect(contextual.getSuggestionsCount() == 2, "different subjects in the same request");
        check(contextual, 0, repeated.indexOf("пишкт"), 5, TYPO, "пишет");
        check(contextual, 1, repeated.lastIndexOf("пишкт"), 5, TYPO, "пишут");
        reviewed("сможешли ты", "сможешли", "сможешь ли", TYPO);
        reviewed("🙂 он ответилбы раньше", "ответилбы", "ответил бы", TYPO);
        reviewed("😅 согласно приказа", "приказа", "приказу", GRAMMAR);
        reviewed("вопреки прогнозов", "прогнозов", "прогнозам", GRAMMAR);
        reviewOnly("🙂 Мы обсудили о поездке.", "о поездке", "поездку", GRAMMAR);
        reviewOnly("🙂 Это проект, которому мы гордимся.", "которому", "которым", GRAMMAR);
        reviewOnly("Задание выполненно вовремя.", "выполненно", "выполнено", TYPO);
        reviewOnly("Устройство должно включится автоматически.", "включится", "включиться", TYPO);
        reviewOnly("Он снова учиться.", "учиться", "учится", TYPO);
        reviewOnly("Позвони в течении 15 минут.", "в течении", "в течение", TYPO);
        reviewOnly("Это река, который впадает в озеро.", "который", "которая", GRAMMAR);
        reviewOnly("🙂 Редактор открыл новую статью, который мы вчера подготовили для журнала.",
                "который", "которую", GRAMMAR);
        reviewOnly("Когда стало темно, турист заметил высокую башню, который возвышалась над морем, "
                + "и достал камеру.", "который", "которая", GRAMMAR);
        reviewOnly("🙂 Я хочу, что бы ты пришёл.", "что бы", "чтобы", TYPO);
        reviewOnly("Чтобы ты ни выбрал, я тебя поддержу.", "Чтобы", "Что бы", TYPO);
        for (String text : new String[]{"Трамвайный маршрут изменили утром.", "Сейчас ему не спится.",
                "Не знаю, что бы ты выбрал.", "Он то место уже видел.",
                "Археологи исследовали поселение готов."}) {
            check(reply(text, 1, false).sentence(), 0, 0, 0, 0, null);
        }
        expect(reply("приказа", 1, true).word().getSuggestionsAttributes() == 0,
                "the noun alone has no governing preposition");
        SuggestionsInfo typo = reply("докумнеты", 1, true).word();
        expect(typo.getSuggestionsAttributes() == TYPO && typo.getSuggestionsCount() == 1
                && "документы".equals(typo.getSuggestionAt(0)), "unambiguous raw word");
        for (String fragment : new String[] {"докумен", "алгорит", "спутнки", "врутли", "мокбы",
                "@докумнеты", "докумнеты.txt", "я отослал докум", "согласно графика"}) {
            check(reply(fragment, 1, false).sentence(), 0, 0, 0, 0, null);
        }
        check(reply("неотвечаеш", 1, true).sentence(), 0, 0, 0, 0, null);
        check(reply("прлграмма", 1, true).sentence(), 0, 0, 9, TYPO, "программа");
        // A raw-word callback may not replace just a substring. No adjacent-key
        // guess for a valid form or a handle.
        for (String text : new String[] {"новая прлграмма", "программа", "@наьираемого",
                "набираемого", "натираемого", "@прлграмма", "клавратура.txt"}) {
            SuggestionsInfo word = reply(text, 1, true).word();
            expect(word.getSuggestionsAttributes() == 0 && word.getSuggestionsCount() == 0,
                    "unwanted raw-word correction: " + text);
        }
        String pair = "🙂 проверка наьираемого текста";
        for (int limit : new int[] {0, 1, 2, 5}) {
            SentenceSuggestionsInfo sentence = reply(pair, limit, false).sentence();
            expect(sentence.getSuggestionsCount() == 1 && sentence.getOffsetAt(0) == 12
                    && sentence.getLengthAt(0) == 11, "one underline for two choices");
            for (SuggestionsInfo options : new SuggestionsInfo[]{sentence.getSuggestionsInfoAt(0),
                    reply("наьираемого", limit, true).word()}) {
                expect(options.getCookie() == -19 && options.getSequence() == 42, "tie identity");
                expect(options.getSuggestionsAttributes() == TYPO, "not a recommended correction");
                expect(options.getSuggestionsCount() == (limit < 2 ? 0 : 2), "tie budget");
                if (limit >= 2) {
                    java.util.List<String> words = java.util.Arrays.asList(
                            options.getSuggestionAt(0), options.getSuggestionAt(1));
                    expect(words.contains("набираемого") && words.contains("натираемого"),
                            "both choices or neither");
                }
            }
        }
        check(reply("ты недосыпаеш", 1, false).sentence(), 0, 0, 0, 0, null);
        check(reply("Я не знаю ответа.", 5, false).sentence(), 0, 0, 0, 0, null);
        check(reply("", 0, false).sentence(), 0, 0, 0, 0, null);
        check(reply("Я\ud800", 1, false).sentence(), 0, 0, 0, 0, null);
        SuggestionsInfo single = reply("незнаю", 1, true).word();
        expect(single.getCookie() == -19 && single.getSequence() == 42
                && single.getSuggestionsAttributes() == TYPO
                && single.getSuggestionsCount() == 1 && "не знаю".equals(single.getSuggestionAt(0)), "word result");
        expect(reply("Я незнаю ответа.", 5, true).word().getSuggestionsCount() == 0,
                "word checking cannot substitute a partial match");
        check(reply("я не знаю", 1, false).sentence(), 0, 0, 0, 0, null);
        check(reply("сабака", 1, false).sentence(), 0, 0, 6, TYPO, "собака");
        System.out.println("SpellReplies: host JNI + Android framework results passed");
    }
}
