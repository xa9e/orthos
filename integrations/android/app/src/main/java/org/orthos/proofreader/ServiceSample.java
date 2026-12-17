package org.orthos.proofreader;

import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SuggestionsInfo;

/** The probe is successful only if Android returns the expected actionable replacement. */
enum ServiceSample {
    MISSING, UNDERLINE_ONLY, REPLACEMENT;

    static final String TEXT = "Я незнаю ответа.";
    static final int FLAGS = SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO
            | SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;

    static ServiceSample evaluate(SentenceSuggestionsInfo[] results) {
        ServiceSample result = MISSING;
        if (results == null) return result;
        for (SentenceSuggestionsInfo sentence : results) {
            if (sentence == null) continue;
            for (int i = 0; i < sentence.getSuggestionsCount(); i++) {
                SuggestionsInfo mark = sentence.getSuggestionsInfoAt(i);
                if (mark == null || (mark.getSuggestionsAttributes() & FLAGS) == 0
                        || sentence.getOffsetAt(i) != TEXT.indexOf("незнаю")
                        || sentence.getLengthAt(i) != "незнаю".length()) continue;
                result = UNDERLINE_ONLY;
                for (int k = 0; k < mark.getSuggestionsCount(); k++) {
                    if ("не знаю".equals(mark.getSuggestionAt(k))) return REPLACEMENT;
                }
            }
        }
        return result;
    }
}
