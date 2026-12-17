package org.orthos.proofreader;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Immutable snapshot of the editor. No issue or hint is itself an instruction to edit. */
final class Review {
    static final int LIMIT = 16_384;

    final String source;
    final boolean strict;
    final Issue[] issues;
    final int total;
    final boolean truncated;
    final boolean canFix;

    static Review check(String text, boolean strict) throws JSONException {
        return new Review(text, strict, result(NativeProofreader.check(text, strict)));
    }

    private static JSONObject result(String json) throws JSONException {
        JSONObject result = new JSONObject(json);
        if (!result.getBoolean("ok")) throw new JSONException("Local engine rejected request");
        return result;
    }

    Review(String text, boolean strict, JSONObject result) throws JSONException {
        source = text;
        this.strict = strict;
        JSONArray found = result.getJSONArray("issues");
        total = result.getInt("total");
        truncated = result.getBoolean("truncated");
        if (total < found.length() || truncated != (total > found.length())) {
            throw new JSONException("Inconsistent review size");
        }
        canFix = !truncated && result.getBoolean("can_fix");
        issues = new Issue[found.length()];
        for (int i = 0; i < issues.length; i++) {
            issues[i] = new Issue(source, found.getJSONObject(i));
        }
    }

    String preview() throws JSONException {
        if (!canFix) throw new IllegalStateException("No fix plan");
        String fixed = result(NativeProofreader.fix(source, strict)).getString("text");
        if (fixed.length() > LIMIT || fixed.isEmpty()) throw new JSONException("Invalid result");
        return fixed;
    }

    static final class Issue {
        final int start;
        final int end;
        final String fragment;
        final String replacement;
        final String message;

        Issue(String source, JSONObject entry) throws JSONException {
            start = entry.getInt("start");
            end = entry.getInt("end");
            if (start > end || !boundary(source, start) || !boundary(source, end)) {
                throw new JSONException("Invalid UTF-16 issue span");
            }
            fragment = source.substring(start, end);
            replacement = entry.optBoolean("verified") && !entry.isNull("replacement")
                    ? entry.getString("replacement") : null;
            message = entry.getString("message");
        }

        private static boolean boundary(String text, int index) {
            return index >= 0 && index <= text.length()
                    && (index == text.length() || !Character.isLowSurrogate(text.charAt(index)));
        }

        static String visible(String text) {
            // Distinguish whitespace-only fixes and don't split an emoji when abbreviating.
            int length = text.codePointCount(0, text.length());
            String shortText = length <= 48 ? text : text.substring(0, text.offsetByCodePoints(0, 47)) + "…";
            return shortText.replace(' ', '·').replace('\n', '↵').replace('\t', '→')
                    .replace('\r', '↵').replace('\u00a0', '⍽');
        }
    }
}
