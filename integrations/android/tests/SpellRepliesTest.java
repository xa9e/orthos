package org.orthos.proofreader;

import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO;

import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SuggestionsInfo;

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

    public static void main(String[] args) {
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
        String review = "🙂 ты неотвечаеш";
        int offset = review.indexOf("неотвечаеш");
        check(reply(review, 1, false).sentence(), 0, offset, "неотвечаеш".length(),
                TYPO, "не отвечаешь");
        check(reply(review, 0, false).sentence(), 0, offset, "неотвечаеш".length(), TYPO, null);
        check(reply("неотвечаеш", 1, true).sentence(), 0, 0, 0, 0, null);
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
