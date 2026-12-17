package org.orthos.proofreader;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Immutable snapshot of the editor. No issue or hint is itself an instruction to edit. */
final class Review {
    static final int LIMIT = 16_384;

    enum Mode {
        CHAT, DOCUMENT, STRICT;

        static Mode restore(String saved) {
            for (Mode mode : values()) if (mode.name().equals(saved)) return mode;
            return CHAT;
        }
    }

    final String source;
    final Mode mode;
    final Issue[] issues;
    final int total;
    final boolean truncated;
    final boolean canFix;

    static Review check(String text, Mode mode) throws JSONException {
        String json = mode == Mode.CHAT ? NativeProofreader.checkFragment(text)
                : NativeProofreader.check(text, mode == Mode.STRICT);
        return new Review(text, mode, result(json));
    }

    private static JSONObject result(String json) throws JSONException {
        JSONObject result = new JSONObject(json);
        if (!result.getBoolean("ok")) throw new JSONException("Local engine rejected request");
        return result;
    }

    private Review(String text, Mode mode, JSONObject result) throws JSONException {
        source = text;
        this.mode = mode;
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
        String json = mode == Mode.CHAT ? NativeProofreader.fixFragment(source)
                : NativeProofreader.fix(source, mode == Mode.STRICT);
        String fixed = result(json).getString("text");
        if (fixed.length() > LIMIT || fixed.isEmpty()) throw new JSONException("Invalid result");
        return fixed;
    }

    // Native exports a pair only after checking both alternatives against the same
    // source. Never turn an incomplete list or a duplicate into a single answer.
    static String[] alternatives(JSONObject entry) throws JSONException {
        JSONArray values = entry.optJSONArray("alternatives");
        if (values == null || values.length() != 2 || !entry.isNull("replacement")
                || entry.optBoolean("verified") || entry.optBoolean("actionable")) {
            return SpellReview.NO_CHOICES;
        }
        String[] pair = new String[2];
        int width = entry.getInt("end") - entry.getInt("start");
        if (width <= 0 || width > 32) return SpellReview.NO_CHOICES;
        for (int i = 0; i < pair.length; i++) {
            Object value = values.get(i);
            if (!(value instanceof String)) return SpellReview.NO_CHOICES;
            pair[i] = (String) value;
            if (pair[i].length() != width) return SpellReview.NO_CHOICES;
            for (int j = 0; j < width; j++) {
                char c = pair[i].charAt(j);
                if ((c < 'А' || c > 'я') && c != 'ё' && c != 'Ё') return SpellReview.NO_CHOICES;
            }
        }
        return pair[0].equals(pair[1]) ? SpellReview.NO_CHOICES : pair;
    }

    static final class Issue {
        final int start;
        final int end;
        final String fragment;
        final String replacement;
        final String[] choices;
        final String message;

        Issue(String source, JSONObject entry) throws JSONException {
            start = entry.getInt("start");
            end = entry.getInt("end");
            if (start > end || !boundary(source, start) || !boundary(source, end)) {
                throw new JSONException("Invalid UTF-16 issue span");
            }
            fragment = source.substring(start, end);
            String candidate = entry.optBoolean("actionable") && !entry.isNull("replacement")
                    ? entry.getString("replacement") : null;
            // Refuse a replacement that would leave the editor unable to check
            // its result. A plain hint or an identical string is not an edit.
            long size = candidate == null ? 0 : source.length() - (end - start) + (long) candidate.length();
            replacement = size > 0 && size <= LIMIT && !fragment.equals(candidate) ? candidate : null;
            String[] pair = alternatives(entry);
            choices = pair.length == 2 && !fragment.equals(pair[0]) && !fragment.equals(pair[1])
                    ? pair : SpellReview.NO_CHOICES;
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
