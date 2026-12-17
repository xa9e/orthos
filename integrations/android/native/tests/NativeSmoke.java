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
        String limit = "😀".repeat(8192);
        expect(NativeProofreader.check(limit, false), "\"ok\":true");
        expect(NativeProofreader.fix(limit + "я", false), "\"ok\":false");
        System.out.println("JNI smoke passed");
    }
}
