package org.orthos.proofreader;

import android.os.Build;
import android.service.textservice.SpellCheckerService;
import android.text.Spanned;
import android.text.style.SuggestionSpan;
import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SuggestionsInfo;
import android.view.textservice.TextInfo;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.Collections;
import java.util.List;

/** System text service, not an IME. Android schedules the requests on an IPC thread. */
public final class OrthosSpellCheckerService extends SpellCheckerService {
    @Override public Session createSession() {
        return new RussianSession();
    }

    // Package-visible so host tests can supply Android's locale/capability
    // getters without replacing any of the actual Binder callbacks.
    static class RussianSession extends Session {
        private static final int MAX_BATCH = 128;
        private int supported;

        @Override public void onCreate() {
            int attributes = Build.VERSION.SDK_INT >= 31
                    ? getSupportedAttributes() : SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO;
            supported = SpellReview.supported(getLocale(), attributes);
        }

        private Reply review(TextInfo input, int limit, boolean word, SpellReview.Budget budget) {
            if (input == null) return new Reply(0, 0, Collections.emptyList());
            return new Reply(input.getCookie(), input.getSequence(),
                    check(input.getCharSequence(), supported, limit, word, budget));
        }

        // Do not call the default implementation: it splits sentences into words,
        // losing the context needed for e.g. subject/predicate agreement.
        @Override public SentenceSuggestionsInfo[] onGetSentenceSuggestionsMultiple(
                TextInfo[] inputs, int limit) {
            if (inputs == null || inputs.length > MAX_BATCH) return new SentenceSuggestionsInfo[0];
            SpellReview.Budget budget = new SpellReview.Budget();
            SentenceSuggestionsInfo[] output = new SentenceSuggestionsInfo[inputs.length];
            for (int i = 0; i < inputs.length; i++) {
                output[i] = review(inputs[i], limit, false, budget).sentence();
            }
            return output;
        }

        @Override public SuggestionsInfo onGetSuggestions(TextInfo input, int limit) {
            return review(input, limit, true, new SpellReview.Budget()).word();
        }

        @Override public SuggestionsInfo[] onGetSuggestionsMultiple(
                TextInfo[] inputs, int limit, boolean sequentialWords) {
            if (inputs == null || inputs.length > MAX_BATCH) return new SuggestionsInfo[0];
            SpellReview.Budget budget = new SpellReview.Budget();
            SuggestionsInfo[] output = new SuggestionsInfo[inputs.length];
            for (int i = 0; i < inputs.length; i++) {
                output[i] = review(inputs[i], limit, true, budget).word();
            }
            return output;
        }
    }

    static List<SpellReview.Mark> check(CharSequence raw, int supported, int limit,
                                        boolean word, SpellReview.Budget budget) {
        if (supported == 0 || !budget.take(raw)) return Collections.emptyList();
        try {
            String text = raw.toString();
            // The editor can supply a single word or an unfinished sentence.
            JSONObject result = new JSONObject(NativeProofreader.checkFragment(text));
            if (!result.getBoolean("ok")) return Collections.emptyList();
            SpellReview review = new SpellReview(text, supported, limit, word);
            JSONArray issues = result.getJSONArray("issues");
            // Prefer actionable edits over overlapping diagnostics. A textual hint
            // or explanation is never inserted into someone's message.
            for (int pass = 0; pass < 2; pass++) {
                for (int i = 0; i < issues.length() && review.marks.size() < SpellReview.MAX_MARKS; i++) {
                    JSONObject issue = issues.getJSONObject(i);
                    boolean actionable = issue.optBoolean("actionable", false);
                    String[] choices = Review.alternatives(issue);
                    if ((actionable || choices.length == 2) != (pass == 0)) continue;
                    review.add(issue.getString("rule_id"), issue.getString("severity"),
                            issue.getInt("start"), issue.getInt("end"), actionable,
                            issue.isNull("replacement") ? null : issue.getString("replacement"), choices);
                }
            }
            if (!word && raw instanceof Spanned && !result.getBoolean("truncated")
                    && review.marks.size() < SpellReview.MAX_MARKS) {
                Spanned input = (Spanned) raw;
                SuggestionSpan[] old = input.getSpans(0, input.length(), SuggestionSpan.class);
                for (int i = 0; i < old.length && i < SpellReview.MAX_MARKS; i++) {
                    int flags = old[i].getFlags();
                    if ((flags & (SuggestionSpan.FLAG_MISSPELLED | SuggestionSpan.FLAG_GRAMMAR_ERROR)) != 0) {
                        review.clearPrevious(input.getSpanStart(old[i]), input.getSpanEnd(old[i]));
                    }
                }
            }
            return review.marks;
        } catch (JSONException | RuntimeException | LinkageError unavailable) {
            // Fail closed. Do not log the input, the native response or exception details.
            return Collections.emptyList();
        }
    }

    /** Request identity belongs to the editor. Forward it even for skipped or clean inputs. */
    static final class Reply {
        private final int cookie, sequence;
        private final List<SpellReview.Mark> marks;

        Reply(int cookie, int sequence, List<SpellReview.Mark> marks) {
            this.cookie = cookie;
            this.sequence = sequence;
            this.marks = marks;
        }

        private SuggestionsInfo suggestion(SpellReview.Mark mark) {
            String[] options = mark == null ? SpellReview.NO_CHOICES : mark.options;
            return new SuggestionsInfo(mark == null ? 0 : mark.attributes, options, cookie, sequence);
        }

        SuggestionsInfo word() {
            return suggestion(marks.isEmpty() ? null : marks.get(0));
        }

        SentenceSuggestionsInfo sentence() {
            // With no SuggestionsInfo, TextView cannot match the cookie/sequence and
            // retire its pending SpellCheckSpan. A neutral zero-length reply can.
            int count = Math.max(1, marks.size());
            SuggestionsInfo[] info = new SuggestionsInfo[count];
            int[] offsets = new int[count];
            int[] lengths = new int[count];
            if (marks.isEmpty()) info[0] = suggestion(null);
            for (int i = 0; i < marks.size(); i++) {
                SpellReview.Mark mark = marks.get(i);
                info[i] = suggestion(mark);
                offsets[i] = mark.start;
                lengths[i] = mark.end - mark.start;
            }
            return new SentenceSuggestionsInfo(info, offsets, lengths);
        }
    }
}
