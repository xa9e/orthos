package org.orthos.proofreader;

import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** One immutable input, never shared between callbacks. All indices are UTF-16, not UTF-8. */
final class SpellReview {
    static final String[] NO_CHOICES = new String[0];
    static final int MAX_SENTENCE = 2048;
    static final int MAX_MARKS = 16;
    static final int MAX_WORDS = 512;
    private static final int MAX_REPLACEMENT = 160;
    private static final int ERRORS = RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR | RESULT_ATTR_LOOKS_LIKE_TYPO;

    static int supported(String locale, int attributes) {
        // The sole advertised subtype is Russian. Some clients pass no explicit locale.
        if (locale != null && !locale.isEmpty()
                && !"ru".equals(Locale.forLanguageTag(locale.replace('_', '-')).getLanguage())) {
            return 0;
        }
        return attributes & ERRORS;
    }

    /** Per IPC call: don't truncate a sentence and thereby invent a grammatical boundary. */
    static final class Budget {
        private int calls = 64;
        private int units = 8192;

        boolean take(CharSequence text) {
            if (text == null || calls == 0 || text.length() > MAX_SENTENCE || text.length() > units) {
                return false;
            }
            for (int i = 0; i < text.length(); i++) {
                if (russian(text.charAt(i))) {
                    // A dense run of tiny words can cost far more than a normal
                    // paragraph of the same length. Reject the whole request, not
                    // an arbitrary prefix. Ordinary editor windows skip the scan.
                    if (text.length() > 2 * MAX_WORDS && tooDense(text)) return false;
                    calls--;
                    units -= text.length();
                    return true;
                }
            }
            return false;
        }
    }

    private static boolean tooDense(CharSequence text) {
        int words = 0;
        boolean inside = false;
        for (int i = 0; i < text.length(); i++) {
            boolean word = Character.isLetterOrDigit(text.charAt(i));
            if (word && !inside && ++words > MAX_WORDS) return true;
            inside = word;
        }
        return false;
    }

    private static boolean russian(char c) {
        return (c >= 'А' && c <= 'я') || c == 'Ё' || c == 'ё';
    }

    static final class Mark {
        final int start, end, attributes;
        final String[] options;

        Mark(int start, int end, int attributes, String[] options) {
            this.start = start;
            this.end = end;
            this.attributes = attributes;
            this.options = options;
        }
    }

    final List<Mark> marks = new ArrayList<>();
    private final String text;
    private final int supported;
    private final int limit;
    private final boolean wholeWord;

    SpellReview(String text, int supported, int limit, boolean wholeWord) {
        this.text = text;
        this.supported = supported;
        // The limit applies per mark, not to the number of underlines in a sentence.
        this.limit = limit;
        this.wholeWord = wholeWord;
    }

    private boolean boundary(int index) {
        return index >= 0 && index <= text.length()
                && (index == text.length() || !Character.isLowSurrogate(text.charAt(index)));
    }

    void add(String rule, String severity, int start, int end, boolean actionable, String candidate) {
        add(rule, severity, start, end, actionable, candidate, SpellReview.NO_CHOICES);
    }

    void add(String rule, String severity, int start, int end, boolean actionable, String candidate,
             String[] choices) {
        boolean pair = choices.length == 2 && !actionable && candidate == null
                && rule.startsWith("ru.orthography.");
        if (marks.size() >= MAX_MARKS || !("error".equals(severity) || "warning".equals(severity)
                || (pair && "info".equals(severity)))
                || !boundary(start) || !boundary(end) || end < start) return;
        int attributes;
        if (rule.startsWith("ru.orthography.")) {
            attributes = supported & RESULT_ATTR_LOOKS_LIKE_TYPO;
        } else if (rule.startsWith("ru.grammar.") || rule.startsWith("ru.syntax.")
                || rule.startsWith("ru.punctuation.") || rule.startsWith("ru.typography.")) {
            // Older editors only understand the original underline flag.
            attributes = (supported & RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR) != 0
                    ? RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR : supported & RESULT_ATTR_LOOKS_LIKE_TYPO;
        } else {
            return; // No style advice or unknown categories while typing.
        }
        if (attributes == 0 || (wholeWord && (start != 0 || end != text.length()))) return;

        // Android cannot underline an empty insertion or make a space easy to tap.
        // Anchor a punctuation gap to the Russian word directly left of it, keeping
        // the edit exactly equivalent: "сервер_" -> "сервер,_" (or a bare comma).
        String original = text.substring(start, end);
        if (original.trim().isEmpty()) {
            if (!rule.startsWith("ru.punctuation.") || original.indexOf('\n') >= 0
                    || original.indexOf('\r') >= 0) return;
            int insertion = start;
            while (start > 0 && russian(text.charAt(start - 1))) start--;
            if (start == insertion) return;
            if (candidate != null) candidate = text.substring(start, insertion) + candidate;
            original = text.substring(start, end);
        }
        // Overlapping popup targets are ambiguous; keep the first (actionable-first caller).
        for (Mark mark : marks) {
            if (start < mark.end && end > mark.start) return;
        }
        if (pair) {
            // Truncating a tie to the first option would manufacture a recommendation.
            boolean both = limit >= 2 && !choices[0].equals(original) && !choices[1].equals(original);
            marks.add(new Mark(start, end, attributes, both ? choices : SpellReview.NO_CHOICES));
            return;
        }
        if (limit < 1 || !actionable || candidate == null || candidate.length() > MAX_REPLACEMENT
                || candidate.trim().isEmpty() || candidate.equals(original)
                || candidate.indexOf('\n') >= 0 || candidate.indexOf('\r') >= 0) {
            candidate = null;
        }
        marks.add(new Mark(start, end, attributes,
                candidate == null ? SpellReview.NO_CHOICES : new String[] {candidate}));
    }

    // AOSP TextView clears an obsolete error only on an exactly matching neutral span.
    void clearPrevious(int start, int end) {
        if (marks.size() >= 2 * MAX_MARKS || !boundary(start) || !boundary(end) || start >= end) return;
        for (Mark mark : marks) {
            if (start == mark.start && end == mark.end) return;
        }
        marks.add(new Mark(start, end, 0, SpellReview.NO_CHOICES));
    }
}
