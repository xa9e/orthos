package org.orthos.proofreader;

// Host-side smoke test of the app's actual NativeProofreader class, not an
// Android instrumentation test. No Android SDK or test framework required.
public final class NativeSmoke {
    private static void expect(String response, String... fields) {
        if (response == null) throw new AssertionError("No JNI response");
        for (String field : fields) {
            if (!response.contains(field)) {
                throw new AssertionError("Expected " + field + " in " + response);
            }
        }
    }

    public static void main(String[] args) {
        expect(NativeProofreader.checkFragment("незнаю"), "\"ok\":false", "OpenCorpora");
        if (NativeProofreader.openDictionary(null) || NativeProofreader.openDictionary("missing")) {
            throw new AssertionError("No fallback for missing dictionaries");
        }
        if (!NativeProofreader.openDictionary(System.getenv("ORTHOS_MORPH_CACHE"))) {
            throw new AssertionError("Set ORTHOS_MORPH_CACHE to the full v2 opencorpora.bincache");
        }
        String sample = "🐈 Сабака вошла в подезд.";
        expect(NativeProofreader.check(sample, false),
            "\"ok\":true", "\"total\":2", "\"start\":3,", "\"end\":9,",
            "\"start\":18,", "\"end\":24,", "\"verified\":true");
        expect(NativeProofreader.fix(sample, false),
            "\"text\":\"🐈 Собака вошла в подъезд.\"", "\"changed\":true", "\"applied\":2");
        expect(NativeProofreader.fix("👩‍💻\0\r\nЁж", false),
            "\"changed\":false", "👩‍💻\\u0000\\r\\nЁж");
        expect(NativeProofreader.check("", false), "\"ok\":true", "\"issues\":[]");
        expect(NativeProofreader.check(null, false), "\"ok\":false");
        expect(NativeProofreader.fix("текст\ud800", false), "\"ok\":false");
        expect(NativeProofreader.check("\udc00", true), "\"ok\":false");
        expect(NativeProofreader.check("Конечно это риск.", false), "\"total\":0");
        expect(NativeProofreader.fix("Конечно это риск.", true), "Конечно, это риск.");
        expect(NativeProofreader.checkFragment("собака"), "\"total\":0");
        expect(NativeProofreader.fixFragment("я незнаю"), "\"text\":\"я не знаю\"", "\"applied\":1");
        expect(NativeProofreader.fixFragment("привет"), "\"changed\":false");
        expect(NativeProofreader.fixFragment(null), "\"ok\":false");
        expect(NativeProofreader.check("собака", false), "\"total\":2");
        expect(NativeProofreader.checkFragment("сабака"), "\"total\":1",
            "\"verified\":true", "\"replacement\":\"собака\"");
        expect(NativeProofreader.checkFragment("незнаю"), "\"verified\":true", "не знаю");
        expect(NativeProofreader.checkFragment("Девочка пришёл"), "\"verified\":true", "Девочка пришла");
        expect(NativeProofreader.check("Новый важный книга.", true), "\"can_fix\":true", "\"verified\":false");
        expect(NativeProofreader.fix("Новый важный книга.", true), "Новая важная книга.");
        expect(NativeProofreader.check("Надо учится.", true), "\"can_fix\":false", "\"verified\":false",
            "\"actionable\":true", "\"replacement\":\"учиться\"");
        expect(NativeProofreader.fix("Надо учится.", true), "\"changed\":false");
        expect(NativeProofreader.checkFragment("ты неотвечаеш"), "не отвечаешь",
            "\"actionable\":true", "\"verified\":false", "\"can_fix\":false");
        expect(NativeProofreader.fixFragment("ты неотвечаеш"), "\"changed\":false");
        String many = "Сабака. ".repeat(101);
        expect(NativeProofreader.check(many, false), "\"truncated\":true", "\"can_fix\":false");
        expect(NativeProofreader.fix(many, false), "\"ok\":false");
        String limit = "😀".repeat(8192);
        expect(NativeProofreader.check(limit, false), "\"ok\":true");
        expect(NativeProofreader.fix(limit + "я", false), "\"ok\":false");
        System.out.println("JNI smoke passed");
    }
}
