package org.orthos.proofreader;

import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SuggestionsInfo;

import org.json.JSONException;
import org.json.JSONObject;

/** Android framework data classes and real host JNI. Does not emulate Binder or render views. */
public final class EditorReviewTest {
    private static void expect(boolean condition, String reason) {
        if (!condition) throw new AssertionError(reason);
    }

    private static ServiceSample response(int start, String... candidates) {
        SuggestionsInfo mark = new SuggestionsInfo(
                SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO, candidates);
        SentenceSuggestionsInfo sentence = new SentenceSuggestionsInfo(
                new SuggestionsInfo[]{mark}, new int[]{start}, new int[]{6});
        return ServiceSample.evaluate(new SentenceSuggestionsInfo[]{sentence});
    }

    public static void main(String[] args) throws Exception {
        if (!NativeProofreader.openDictionary(System.getenv("ORTHOS_MORPH_CACHE"))) {
            throw new AssertionError("Set ORTHOS_MORPH_CACHE to the full v2 opencorpora.bincache");
        }
        expect(ServiceSample.evaluate(null) == ServiceSample.MISSING, "null callback");
        expect(response(3, "не знаю") == ServiceSample.MISSING, "wrong UTF-16 range");
        expect(response(2) == ServiceSample.UNDERLINE_ONLY, "no candidate");
        expect(response(2, "не знаем") == ServiceSample.UNDERLINE_ONLY, "wrong candidate");
        expect(response(2, "не знаем", "не знаю") == ServiceSample.REPLACEMENT,
                "right candidate offered second");
        OrthosSpellCheckerService.Reply live = new OrthosSpellCheckerService.Reply(10, 20,
                OrthosSpellCheckerService.check(ServiceSample.TEXT, ServiceSample.FLAGS, 3,
                        false, new SpellReview.Budget()));
        expect(ServiceSample.evaluate(new SentenceSuggestionsInfo[]{live.sentence()})
                == ServiceSample.REPLACEMENT, "real service reply has the requested correction");

        expect(Review.Mode.restore(null) == Review.Mode.CHAT
                && Review.Mode.restore("old") == Review.Mode.CHAT
                && Review.Mode.restore("STRICT") == Review.Mode.STRICT, "mode restore");
        Review chat = Review.check("если подумать обстрактно, я незнаю", Review.Mode.CHAT);
        expect(chat.canFix && chat.total == 2 && "обстрактно".equals(chat.issues[0].fragment)
                && "абстрактно".equals(chat.issues[0].replacement), "only meaningful errors");
        expect("если подумать абстрактно, я не знаю".equals(chat.preview()),
                "chat preview must not add capital or period");
        expect(Review.check("собака", Review.Mode.CHAT).total == 0, "chat has no document boundaries");
        expect(Review.check("собака", Review.Mode.DOCUMENT).total == 2, "document mode remains available");

        Review edit = Review.check("🐈 Сабака вошла в подезд.", Review.Mode.CHAT);
        expect(edit.canFix && edit.total == 2 && !edit.truncated, "preview available");
        expect(edit.issues[0].start == 3 && edit.issues[0].end == 9
                && "Сабака".equals(edit.issues[0].fragment)
                && "Собака".equals(edit.issues[0].replacement), "pair next to emoji");
        expect("🐈 Собака вошла в подъезд.".equals(edit.preview()), "real preview");
        expect("🐈 Сабака вошла в подезд.".equals(edit.source), "preview cannot change original");

        Review manual = Review.check("ты неотвечаеш", Review.Mode.CHAT);
        expect(!manual.canFix && manual.total == 1
                && "не отвечаешь".equals(manual.issues[0].replacement),
                "manual suggestion is visible without bulk preview");
        Review mixed = Review.check("ты неотвечаеш, сабака", Review.Mode.CHAT);
        expect(mixed.canFix && "ты неотвечаеш, собака".equals(mixed.preview()),
                "bulk preview must leave review-only suggestions alone");

        Review combined = Review.check("Я то письмо отправил вчера. Я хочу, что бы ты пришёл. Сабака здесь.",
                Review.Mode.CHAT);
        expect(combined.total == 2 && combined.canFix
                && "Я то письмо отправил вчера. Я хочу, что бы ты пришёл. Собака здесь.".equals(combined.preview()),
                "the preview must skip a valid object and a manual clause correction");
        expect(Review.check("Материалы доступны зимой.", Review.Mode.STRICT).total == 0,
                "a time adjunct is not an adjective complement");

        Review pair = Review.check("наьираемого", Review.Mode.CHAT);
        expect(!pair.canFix && pair.total == 1 && pair.issues[0].replacement == null
                && pair.issues[0].choices.length == 2, "a tie is not a default edit");
        JSONObject offered = new JSONObject().put("start", 0).put("end", 11).put("message", "x");
        for (String invalid : new String[]{"['набираемого']", "['набираемого', 'набираемого']",
                "['наьираемого', 'натираемого']", "['набираемого', 'fake']"}) {
            offered.put("alternatives", new org.json.JSONArray(invalid));
            expect(new Review.Issue("наьираемого", offered).choices.length == 0,
                    "a malformed alternatives array cannot turn into a single suggestion");
        }

        Review multi = Review.check("Новый важный книга.", Review.Mode.STRICT);
        expect(multi.canFix && "Новая важная книга.".equals(multi.preview()), "multi-stage plan");
        for (Review.Issue issue : multi.issues) {
            expect(!"Новая важный книга".equals(issue.replacement), "hide intermediate edit");
        }
        Review infinitive = Review.check("Надо учится.", Review.Mode.STRICT);
        expect(!infinitive.canFix && infinitive.total == 1 && "учиться".equals(infinitive.issues[0].replacement),
                "dictionary-backed infinitive must be offered, not applied");
        Review unsafe = Review.check("По приезду домой.", Review.Mode.STRICT);
        expect(!unsafe.canFix && unsafe.issues[0].replacement == null, "a hint is not a verified fix");

        StringBuilder longText = new StringBuilder();
        for (int i = 0; i < 101; i++) longText.append("Сабака. ");
        Review clipped = Review.check(longText.toString(), Review.Mode.CHAT);
        expect(clipped.truncated && !clipped.canFix && clipped.total > clipped.issues.length,
                "no partial preview");
        try {
            clipped.preview();
            throw new AssertionError("truncated preview accepted");
        } catch (IllegalStateException expected) {
            // No native edit requested.
        }
        try {
            new Review.Issue("🐈", new JSONObject("{\"start\":1,\"end\":2,\"message\":\"bad\"}"));
            throw new AssertionError("split surrogate accepted");
        } catch (JSONException expected) {
            // A malformed span must never enter a selection or a highlight.
        }
        expect("·↵→".equals(Review.Issue.visible(" \n\t")), "visible whitespace");
        JSONObject entry = new JSONObject().put("start", 0).put("end", 1)
                .put("message", "test").put("actionable", true).put("replacement", "яя");
        String max = new String(new char[Review.LIMIT]).replace('\0', 'я');
        expect(new Review.Issue(max, entry).replacement == null, "expanding beyond the editor limit");
        expect(new Review.Issue("я", entry.put("replacement", "")).replacement == null,
                "empty replacement for entire draft");
        expect(new Review.Issue("я", entry.put("replacement", "я")).replacement == null,
                "no-op correction");
        System.out.println("EditorReview: exact service candidate, offsets and native previews passed");
    }
}
