package org.orthos.proofreader;

import android.app.Activity;
import android.app.Application;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ComponentName;
import android.content.DialogInterface;
import android.content.Intent;
import android.net.Uri;
import android.os.Looper;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.SuggestionSpan;
import android.view.View;
import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SuggestionsInfo;
import android.view.textservice.TextInfo;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;
import java.time.Duration;
import java.util.List;
import java.util.function.BooleanSupplier;

import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.Shadows;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowAlertDialog;

import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
import static android.view.textservice.SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO;
import static org.junit.Assert.*;

/** Real host JNI, Android resources and framework classes; no phone, IME or remote service. */
@RunWith(RobolectricTestRunner.class)
@Config(application = Integration.Ready.class, sdk = {26, 35, 36}, qualifiers = "ru-rRU-w360dp-h800dp-port-xxhdpi")
public class Integration {
    // The harness links only the existing verified dictionary; no Android
    // code has a host path override or needs permission to access storage.
    public static class Ready extends OrthosApplication {
        @Override public File getNoBackupFilesDir() {
            return new File(System.getProperty("orthos.test.storage"));
        }
    }

    @Before public void startup() throws Exception {
        OrthosApplication app = (OrthosApplication) RuntimeEnvironment.getApplication();
        await(() -> app.state() != OrthosApplication.State.OPENING);
        assertEquals(app instanceof Ready ? OrthosApplication.State.READY
                : OrthosApplication.State.MISSING, app.state());
    }

    private static String configuredDictionaryLink() {
        String address = System.getenv("ORTHOS_ANDROID_DICTIONARY_URL");
        return address == null ? "" : address;
    }

    private static String expectedDictionaryLink() {
        String address = configuredDictionaryLink();
        // Pin the public destination independently of the resource used by the app.
        return address.isEmpty() ? "https://github.com/xa9e/orthos/releases/tag/morph-cache-v2" : address;
    }

    @Test @Config(application = OrthosApplication.class)
    public void dictionaryLinkOpensExternallyAndImportRemainsExplicit() throws Exception {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            EditText field = launch.findViewById(R.id.editor);
            field.setText("я незнаю");
            assertFalse(launch.findViewById(R.id.check).isEnabled());
            assertEquals(View.GONE, launch.findViewById(R.id.setup).getVisibility());
            assertEquals(View.VISIBLE, launch.findViewById(R.id.dictionary_pick).getVisibility());
            Button link = launch.findViewById(R.id.dictionary_download);
            assertEquals(View.VISIBLE, link.getVisibility());
            String intro = ((TextView) launch.findViewById(R.id.dictionary_body)).getText().toString();
            assertTrue(intro.contains("orthos-opencorpora-v2.zip"));
            if (configuredDictionaryLink().isEmpty()) {
                assertEquals("Словарь на GitHub", link.getText().toString());
                assertTrue(intro.contains(".zst") && intro.contains("Source code (zip)"));
            } else {
                assertEquals(launch.getString(R.string.dictionary_download), link.getText().toString());
                assertFalse(intro.contains("Source code"));
            }
            assertTrue(link.isEnabled() && link.isFocusable() && link.isClickable());
            assertNull(Shadows.shadowOf(launch).peekNextStartedActivityForResult());
            link.performClick();
            var browser = Shadows.shadowOf(launch).getNextStartedActivityForResult();
            assertEquals(-1, browser.requestCode);
            assertEquals(Intent.ACTION_VIEW, browser.intent.getAction());
            assertTrue(browser.intent.hasCategory(Intent.CATEGORY_BROWSABLE));
            assertEquals("https", browser.intent.getScheme());
            assertTrue("outgoing URL including its full query", expectedDictionaryLink()
                    .equals(browser.intent.getDataString()));
            assertNull(browser.intent.getExtras());
            assertNull(browser.intent.getClipData());
            assertEquals(0, browser.intent.getFlags()
                    & (Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION));
            assertEquals(OrthosApplication.State.MISSING,
                    ((OrthosApplication) launch.getApplication()).state());
            assertEquals("я незнаю", field.getText().toString());
            launch.findViewById(R.id.dictionary_pick).performClick();
            var picker = Shadows.shadowOf(launch).getNextStartedActivityForResult();
            assertEquals(Intent.ACTION_OPEN_DOCUMENT, picker.intent.getAction());
            assertTrue(picker.intent.getBooleanExtra(Intent.EXTRA_LOCAL_ONLY, false));
            launch.onActivityResult(picker.requestCode, Activity.RESULT_OK,
                    new Intent().setData(Uri.parse("file:///not-an-import")));
            TextView error = launch.findViewById(R.id.dictionary_body);
            assertEquals(launch.getString(R.string.dictionary_invalid), error.getText().toString());
            assertEquals("я незнаю", field.getText().toString());
            assertFalse(launch.findViewById(R.id.check).isEnabled());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test @Config(application = OrthosApplication.class)
    public void noBrowserOffersToCopyOnlyTheDictionaryLink() {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        var shadow = Shadows.shadowOf(RuntimeEnvironment.getApplication());
        shadow.checkActivities(true);
        try {
            ClipboardManager clipboard = launch.getSystemService(ClipboardManager.class);
            clipboard.setPrimaryClip(ClipData.newPlainText("before", "не заменять до нажатия"));
            EditText field = launch.findViewById(R.id.editor);
            field.setText("черновик");
            launch.findViewById(R.id.dictionary_download).performClick();
            AlertDialog dialog = ShadowAlertDialog.getLatestAlertDialog();
            assertNotNull(dialog);
            assertTrue(dialog.isShowing());
            assertEquals("не заменять до нажатия", clipboard.getPrimaryClip().getItemAt(0).getText());
            dialog.getButton(DialogInterface.BUTTON_POSITIVE).performClick();
            Shadows.shadowOf(Looper.getMainLooper()).idle();
            assertTrue("only the link is copied", expectedDictionaryLink()
                    .contentEquals(clipboard.getPrimaryClip().getItemAt(0).getText()));
            assertEquals("черновик", field.getText().toString());
        } finally {
            shadow.checkActivities(false);
            activity.pause().stop().destroy();
        }
    }

    private static void await(BooleanSupplier done) throws Exception {
        // Robolectric owns the main looper but Orthos checks on a real worker thread.
        for (int i = 0; i < 400; i++) {
            Shadows.shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(50));
            if (done.getAsBoolean()) return;
            Thread.sleep(10);
        }
        fail("Activity did not publish expected state");
    }

    @Test public void sentenceResponse() {
        String text = "😊 Я незнаю ответа.";
        int attrs = RESULT_ATTR_LOOKS_LIKE_TYPO | RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
        List<SpellReview.Mark> marks = OrthosSpellCheckerService.check(
                text, attrs, 5, false, new SpellReview.Budget());
        SentenceSuggestionsInfo response = new OrthosSpellCheckerService.Reply(36, 42, marks).sentence();
        assertFalse(marks.isEmpty());
        assertEquals(text.indexOf("незнаю"), response.getOffsetAt(0));
        assertEquals("незнаю".length(), response.getLengthAt(0));
        SuggestionsInfo hint = response.getSuggestionsInfoAt(0);
        assertEquals(36, hint.getCookie());
        assertEquals(42, hint.getSequence());
        assertEquals("не знаю", hint.getSuggestionAt(0));
        assertTrue(OrthosSpellCheckerService.check(
                "известный", attrs, 5, true, new SpellReview.Budget()).isEmpty());
    }

    // Robolectric has no textservices Binder. Only substitute the two
    // parameters Android normally supplies when opening a session.
    private static OrthosSpellCheckerService.RussianSession session(String locale) {
        var result = new OrthosSpellCheckerService.RussianSession() {
            @Override public String getLocale() { return locale; }
            @Override public int getSupportedAttributes() { return ServiceSample.FLAGS; }
        };
        result.onCreate();
        return result;
    }

    @Test public void sentenceAndWordCallbacksKeepSeparateContextsAndBudgets() {
        var session = session("ru_RU");
        String source = "🙂 ты неотвечаеш";
        TextInfo full = new TextInfo(source, 7, 10);
        TextInfo alone = new TextInfo("неотвечаеш", 8, 11);
        TextInfo exact = new TextInfo("незнаю", 9, 12);
        SentenceSuggestionsInfo[] batch = session.onGetSentenceSuggestionsMultiple(
                new TextInfo[] {full, alone}, 1);
        assertEquals(2, batch.length);
        assertEquals(6, batch[0].getOffsetAt(0));
        assertEquals(10, batch[0].getLengthAt(0));
        SuggestionsInfo hint = batch[0].getSuggestionsInfoAt(0);
        assertEquals(7, hint.getCookie());
        assertEquals(10, hint.getSequence());
        assertEquals("не отвечаешь", hint.getSuggestionAt(0));
        assertEquals(0, batch[1].getSuggestionsInfoAt(0).getSuggestionsAttributes());
        assertEquals(0, session.onGetSuggestions(full, 1).getSuggestionsCount());
        assertEquals(0, session.onGetSuggestions(alone, 1).getSuggestionsAttributes());
        SuggestionsInfo[] words = session.onGetSuggestionsMultiple(
                new TextInfo[] {new TextInfo("ты"), alone, exact}, 1, false);
        assertEquals(3, words.length);
        assertEquals(8, words[1].getCookie());
        assertEquals(11, words[1].getSequence());
        assertEquals(0, words[1].getSuggestionsCount());
        assertEquals("не знаю", words[2].getSuggestionAt(0));
        assertEquals(0, session("en_US").onGetSuggestions(exact, 1).getSuggestionsAttributes());

        TextInfo clause = new TextInfo("😅 согласно приказа", 53, 88);
        SentenceSuggestionsInfo grammar = session.onGetSentenceSuggestionsMultiple(
                new TextInfo[] {clause}, 1)[0];
        assertEquals(clause.getText().indexOf("приказа"), grammar.getOffsetAt(0));
        assertEquals("приказа".length(), grammar.getLengthAt(0));
        SuggestionsInfo noun = grammar.getSuggestionsInfoAt(0);
        assertEquals(android.os.Build.VERSION.SDK_INT < 31 ? RESULT_ATTR_LOOKS_LIKE_TYPO
                : RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR, noun.getSuggestionsAttributes());
        assertEquals("приказу", noun.getSuggestionAt(0));
        assertEquals(0, session.onGetSuggestions(new TextInfo("приказа"), 1)
                .getSuggestionsAttributes());

        // The shared callback budget is not reset between words. Return a
        // neutral result with the correct identity once it is exhausted.
        TextInfo[] many = new TextInfo[65];
        for (int i = 0; i < many.length; i++) many[i] = new TextInfo("незнаю", 4, i);
        SuggestionsInfo[] limited = session.onGetSuggestionsMultiple(many, 1, false);
        assertEquals(65, limited.length);
        assertEquals("не знаю", limited[63].getSuggestionAt(0));
        assertEquals(0, limited[64].getSuggestionsAttributes());
        assertEquals(64, limited[64].getSequence());
        assertEquals("не знаю", session.onGetSuggestions(exact, 1).getSuggestionAt(0));
    }

    @Test public void nearbyKeySuggestionsNeedOnlyTextAndRespectTheCallbackShape() {
        var session = session("ru_RU");
        TextInfo input = new TextInfo("🧑‍💻 новая прлграмма работает", 16, 41);
        SentenceSuggestionsInfo sentence = session.onGetSentenceSuggestionsMultiple(
                new TextInfo[] {input}, 1)[0];
        assertEquals(1, sentence.getSuggestionsCount());
        assertEquals(12, sentence.getOffsetAt(0)); // The ZWJ emoji occupies five UTF-16 units.
        assertEquals(9, sentence.getLengthAt(0));
        SuggestionsInfo chosen = sentence.getSuggestionsInfoAt(0);
        assertEquals(16, chosen.getCookie());
        assertEquals(41, chosen.getSequence());
        assertEquals(RESULT_ATTR_LOOKS_LIKE_TYPO, chosen.getSuggestionsAttributes());
        assertEquals("программа", chosen.getSuggestionAt(0));

        TextInfo word = new TextInfo("прлграмма", 17, 42);
        assertEquals("программа", session.onGetSuggestions(word, 1).getSuggestionAt(0));
        assertEquals(0, session.onGetSuggestions(input, 1).getSuggestionsCount());
        assertEquals(0, session.onGetSuggestions(new TextInfo("наьираемого"), 1)
                .getSuggestionsCount());
        SuggestionsInfo tie = session.onGetSuggestions(new TextInfo("наьираемого"), 2);
        assertEquals(2, tie.getSuggestionsCount());
        assertEquals(RESULT_ATTR_LOOKS_LIKE_TYPO, tie.getSuggestionsAttributes());
        SuggestionsInfo underline = session.onGetSuggestions(word, 0);
        assertEquals(RESULT_ATTR_LOOKS_LIKE_TYPO, underline.getSuggestionsAttributes());
        assertEquals(0, underline.getSuggestionsCount());
        assertEquals(0, session("en_US").onGetSuggestions(word, 1).getSuggestionsAttributes());
    }

    @Test public void sentenceSuggestionsUseOnlyTheirOwnPronoun() {
        var session = session("ru_RU");
        TextInfo singular = new TextInfo("🙂 он пишкт", 43, 51);
        TextInfo plural = new TextInfo("🙂 они пишкт", 43, 52);
        TextInfo alone = new TextInfo("пишкт", 43, 53);
        SentenceSuggestionsInfo[] replies = session.onGetSentenceSuggestionsMultiple(
                new TextInfo[] {singular, plural, alone}, 5);
        assertEquals(3, replies.length);
        for (int i = 0; i < 2; i++) {
            assertEquals(1, replies[i].getSuggestionsCount());
            SuggestionsInfo hint = replies[i].getSuggestionsInfoAt(0);
            assertEquals(43, hint.getCookie());
            assertEquals(51 + i, hint.getSequence());
            assertEquals(RESULT_ATTR_LOOKS_LIKE_TYPO, hint.getSuggestionsAttributes());
            assertEquals(1, hint.getSuggestionsCount());
            assertEquals(6 + i, replies[i].getOffsetAt(0));
            assertEquals(5, replies[i].getLengthAt(0));
            assertEquals(i == 0 ? "пишет" : "пишут", hint.getSuggestionAt(0));
        }
        SuggestionsInfo neutral = replies[2].getSuggestionsInfoAt(0);
        assertEquals(43, neutral.getCookie());
        assertEquals(53, neutral.getSequence());
        assertEquals(0, neutral.getSuggestionsCount());
        assertEquals(0, neutral.getSuggestionsAttributes());
        // A keyboard that sends isolated words has not supplied a sentence.
        SuggestionsInfo[] words = session.onGetSuggestionsMultiple(
                new TextInfo[] {new TextInfo("они"), alone}, 5, true);
        assertEquals(0, words[1].getSuggestionsCount());
        assertEquals(0, words[1].getSuggestionsAttributes());
    }

    @Test public void obsoleteUnderlineGetsExactNeutralReplyAfterAcceptance() {
        SpannableString corrected = new SpannableString("🙂 ты не отвечаешь");
        int start = 6;
        SuggestionSpan old = new SuggestionSpan(RuntimeEnvironment.getApplication(),
                new String[] {"не отвечаешь"}, SuggestionSpan.FLAG_MISSPELLED);
        corrected.setSpan(old, start, corrected.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        TextInfo input = new TextInfo(corrected, 0, corrected.length(), 53, 97);
        SentenceSuggestionsInfo cleared = session("ru").onGetSentenceSuggestionsMultiple(
                new TextInfo[] {input}, 1)[0];
        assertEquals(1, cleared.getSuggestionsCount());
        assertEquals(start, cleared.getOffsetAt(0));
        assertEquals(corrected.length() - start, cleared.getLengthAt(0));
        SuggestionsInfo neutral = cleared.getSuggestionsInfoAt(0);
        assertEquals(0, neutral.getSuggestionsAttributes());
        assertEquals(0, neutral.getSuggestionsCount());
        assertEquals(53, neutral.getCookie());
        assertEquals(97, neutral.getSequence());
    }

    @Test public void repeatsLoseOldUnderlinesButKeepIndependentSpellingActions() throws Exception {
        String source = "🧑‍💻 спасиибо, колличество";
        SpannableString marked = new SpannableString(source);
        int start = source.indexOf("спасиибо");
        SuggestionSpan obsolete = new SuggestionSpan(RuntimeEnvironment.getApplication(),
                new String[] {"спасибо"}, SuggestionSpan.FLAG_MISSPELLED);
        marked.setSpan(obsolete, start, source.indexOf(','), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        TextInfo input = new TextInfo(marked, 0, marked.length(), 42, 77);
        SentenceSuggestionsInfo result = session("ru").onGetSentenceSuggestionsMultiple(
                new TextInfo[] {input}, 1)[0];
        assertEquals(2, result.getSuggestionsCount());
        int clear = result.getOffsetAt(0) == start ? 0 : 1;
        assertEquals(start, result.getOffsetAt(clear));
        assertEquals("спасиибо".length(), result.getLengthAt(clear));
        assertEquals(0, result.getSuggestionsInfoAt(clear).getSuggestionsAttributes());
        assertEquals(0, result.getSuggestionsInfoAt(clear).getSuggestionsCount());
        int keep = 1 - clear;
        assertEquals(source.indexOf("колличество"), result.getOffsetAt(keep));
        assertEquals("колличество".length(), result.getLengthAt(keep));
        SuggestionsInfo hint = result.getSuggestionsInfoAt(keep);
        assertEquals(RESULT_ATTR_LOOKS_LIKE_TYPO, hint.getSuggestionsAttributes());
        assertEquals("количество", hint.getSuggestionAt(0));

        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            LinearLayout issues = launch.findViewById(R.id.issues);
            field.setText(source);
            await(() -> issues.getChildCount() == 1);
            assertEquals(View.GONE, launch.findViewById(R.id.preview).getVisibility());
            field.setSelection(start + 1);
            assertEquals(View.GONE, launch.findViewById(R.id.apply_selected).getVisibility());
            issues.getChildAt(0).findViewById(R.id.apply_one).performClick();
            assertEquals("🧑‍💻 спасиибо, количество", field.getText().toString());
            launch.findViewById(R.id.undo).performClick();
            assertEquals(source, field.getText().toString());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test public void editorRoundTrip() throws Exception {
        Application app = RuntimeEnvironment.getApplication();
        assertEquals("org.orthos.proofreader", app.getPackageName());
        assertEquals("Orthos", app.getString(R.string.app_name));
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            assertEquals("", field.getText().toString());
            assertEquals(View.VISIBLE, launch.findViewById(R.id.setup).getVisibility());
            launch.findViewById(R.id.demo).performClick();
            String original = field.getText().toString();
            assertEquals(launch.getString(R.string.demo_text), original);
            await(() -> launch.findViewById(R.id.preview).getVisibility() == View.VISIBLE);
            LinearLayout issues = launch.findViewById(R.id.issues);
            assertEquals(2, issues.getChildCount());
            launch.findViewById(R.id.preview).performClick();
            await(() -> launch.findViewById(R.id.preview_panel).getVisibility() == View.VISIBLE);
            assertEquals(original, field.getText().toString());
            launch.findViewById(R.id.apply).performClick();
            assertEquals("я не знаю, как объяснить это абстрактно", field.getText().toString());
            launch.findViewById(R.id.undo).performClick();
            assertEquals(original, field.getText().toString());

            // Changing the document must supersede the asynchronous reply to the old text.
            field.setText("Точно незнаю!");
            launch.findViewById(R.id.check).performClick();
            field.setText("Это правильно.");
            TextView status = launch.findViewById(R.id.status);
            await(() -> launch.getString(R.string.clean).contentEquals(status.getText()));
            assertEquals(0, issues.getChildCount());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test public void tapOneSuggestionWithoutApprovingItsNeighbours() throws Exception {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            LinearLayout issues = launch.findViewById(R.id.issues);
            String source = "🙂 ты неотвечаеш, сабака";
            field.setText(source);
            await(() -> issues.getChildCount() == 2);
            View first = issues.getChildAt(0);
            View applyOne = first.findViewById(R.id.apply_one);
            assertEquals(View.VISIBLE, applyOne.getVisibility());
            first.performClick();
            assertEquals(source.indexOf("неотвечаеш"), field.getSelectionStart());
            assertEquals(source.indexOf(','), field.getSelectionEnd());
            assertEquals(source, field.getText().toString());

            // A bulk preview must not take the review-only candidate, and
            // manually accepting that candidate must not take the bulk one.
            launch.findViewById(R.id.preview).performClick();
            await(() -> launch.findViewById(R.id.preview_panel).getVisibility() == View.VISIBLE);
            TextView preview = launch.findViewById(R.id.preview_text);
            assertEquals("🙂 ты неотвечаеш, собака", preview.getText().toString());
            applyOne.performClick();
            assertEquals("🙂 ты не отвечаешь, сабака", field.getText().toString());
            assertEquals("🙂 ты не отвечаешь".length(), field.getSelectionEnd());
            assertEquals(View.GONE, launch.findViewById(R.id.preview_panel).getVisibility());
            launch.findViewById(R.id.apply).performClick();
            assertEquals("🙂 ты не отвечаешь, сабака", field.getText().toString());

            launch.findViewById(R.id.undo).performClick();
            assertEquals(source, field.getText().toString());
            await(() -> issues.getChildCount() == 2);
            applyOne.performClick(); // Detached old card, but identical text.
            assertEquals(source, field.getText().toString());
            View fresh = issues.getChildAt(0).findViewById(R.id.apply_one);
            field.setText("Я уже отвечаю.");
            fresh.performClick();
            assertEquals("Я уже отвечаю.", field.getText().toString());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test public void changingOnlyThePronounInvalidatesAnOldSuggestion() throws Exception {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            LinearLayout issues = launch.findViewById(R.id.issues);
            field.setText("🙂 она пишкт");
            await(() -> issues.getChildCount() == 1);
            View old = issues.getChildAt(0).findViewById(R.id.apply_one);
            assertTrue(old.getContentDescription().toString().contains("пишет"));
            assertEquals(View.GONE, launch.findViewById(R.id.preview).getVisibility());
            // The highlighted fragment AND its offsets stay identical.
            field.getText().replace(5, 6, "и");
            await(() -> issues.getChildCount() == 1);
            View current = issues.getChildAt(0).findViewById(R.id.apply_one);
            assertTrue(current.getContentDescription().toString().contains("пишут"));
            old.performClick();
            assertEquals("🙂 они пишкт", field.getText().toString());
            current.performClick();
            assertEquals("🙂 они пишут", field.getText().toString());
            launch.findViewById(R.id.undo).performClick();
            assertEquals("🙂 они пишкт", field.getText().toString());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test public void anAmbiguousKeyNeedsAnExplicitChoiceInTheCurrentDraft() throws Exception {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            LinearLayout issues = launch.findViewById(R.id.issues);
            String source = "🙂 проверка наьираемого текста";
            field.setText(source);
            await(() -> issues.getChildCount() == 1);
            View card = issues.getChildAt(0);
            assertEquals(View.GONE, launch.findViewById(R.id.preview).getVisibility());
            assertEquals(View.GONE, card.findViewById(R.id.apply_one).getVisibility());
            LinearLayout choices = card.findViewById(R.id.choices);
            assertEquals(2, choices.getChildCount());
            assertEquals(launch.getString(R.string.did_you_mean),
                    ((TextView) card.findViewById(R.id.message)).getText().toString());
            TextView first = (TextView) choices.getChildAt(0);
            TextView second = (TextView) choices.getChildAt(1);
            String a = first.getText().toString(), b = second.getText().toString();
            assertTrue(java.util.Arrays.asList(a, b).containsAll(
                    java.util.Arrays.asList("набираемого", "натираемого")));
            first.performClick();
            assertEquals(source.replace("наьираемого", a), field.getText().toString());
            launch.findViewById(R.id.undo).performClick();
            await(() -> issues.getChildCount() == 1);
            second.performClick(); // Obsolete card, identical text but a new revision.
            assertEquals(source, field.getText().toString());
            field.setSelection(13);
            LinearLayout selection = launch.findViewById(R.id.selected_choices);
            assertEquals(2, selection.getChildCount());
            View old = selection.getChildAt(1);
            field.setSelection(0);
            old.performClick();
            assertEquals(source, field.getText().toString());
            field.setSelection(13);
            selection.getChildAt(1).performClick();
            assertEquals(source.replace("наьираемого", b), field.getText().toString());
            assertEquals(23, field.getSelectionEnd());
            assertEquals(View.GONE, selection.getVisibility());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test public void frontedPurposeIsAChoiceNotABulkEdit() throws Exception {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            LinearLayout issues = launch.findViewById(R.id.issues);
            String draft = "что бы успеть на поезд, выходи заранее";
            field.setText(draft);
            await(() -> issues.getChildCount() == 1);
            assertEquals(View.GONE, launch.findViewById(R.id.preview).getVisibility());
            assertEquals(draft, field.getText().toString());
            View apply = issues.getChildAt(0).findViewById(R.id.apply_one);
            assertEquals(View.VISIBLE, apply.getVisibility());
            apply.performClick();
            assertEquals("чтобы успеть на поезд, выходи заранее", field.getText().toString());
            launch.findViewById(R.id.undo).performClick();
            assertEquals(draft, field.getText().toString());
            await(() -> issues.getChildCount() == 1);
            field.setText("что бы почитать, пока мы ждём?");
            launch.findViewById(R.id.check).performClick();
            TextView status = launch.findViewById(R.id.status);
            await(() -> launch.getString(R.string.clean).contentEquals(status.getText()));
            assertEquals(0, issues.getChildCount());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test public void tapUnderlineUsesOnlyTheVisibleActionableCandidate() throws Exception {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            LinearLayout issues = launch.findViewById(R.id.issues);
            View accept = launch.findViewById(R.id.apply_selected);
            field.setText("вот докумнеты");
            await(() -> issues.getChildCount() == 1);
            assertEquals(View.GONE, launch.findViewById(R.id.preview).getVisibility());
            field.setSelection(5);
            assertEquals(View.VISIBLE, accept.getVisibility());
            field.setSelection(0);
            assertEquals(View.GONE, accept.getVisibility());
            accept.performClick();
            assertEquals("вот докумнеты", field.getText().toString());
            field.setSelection(5);
            accept.performClick();
            assertEquals("вот документы", field.getText().toString());
            assertEquals(View.GONE, accept.getVisibility());

            choose(launch, Review.Mode.STRICT);
            field.setText("Надо учится.");
            await(() -> issues.getChildCount() == 1);
            field.setSelection(7);
            assertEquals(View.VISIBLE, accept.getVisibility());
            assertEquals(View.GONE, launch.findViewById(R.id.preview).getVisibility());
            assertEquals("Надо учится.", field.getText().toString());
            accept.performClick();
            assertEquals("Надо учиться.", field.getText().toString());

            // A raw legacy hint without a review proof must still be inert.
            field.setText("По приезду домой.");
            await(() -> issues.getChildCount() == 1);
            field.setSelection(7);
            assertEquals(View.GONE, accept.getVisibility());
            assertEquals(View.GONE, issues.getChildAt(0).findViewById(R.id.apply_one).getVisibility());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    private static void choose(MainActivity launch, Review.Mode mode) {
        launch.findViewById(R.id.profile).performClick();
        AlertDialog picker = ShadowAlertDialog.getLatestAlertDialog();
        assertTrue(picker.isShowing());
        Shadows.shadowOf(picker).clickOnItem(mode.ordinal());
    }

    @Test public void chatIsTheDefaultAndPreviewCannotLeakAcrossProfiles() throws Exception {
        var activity = Robolectric.buildActivity(MainActivity.class).setup();
        MainActivity launch = activity.get();
        try {
            ProofEditor field = launch.findViewById(R.id.editor);
            assertEquals(0, field.getInputType() & android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
            TextView status = launch.findViewById(R.id.status);
            LinearLayout issues = launch.findViewById(R.id.issues);
            field.setText("собака");
            await(() -> launch.getString(R.string.clean).contentEquals(status.getText()));
            choose(launch, Review.Mode.DOCUMENT);
            await(() -> issues.getChildCount() == 2);
            field.setText("Я незнаю ответа.");
            await(() -> launch.findViewById(R.id.preview).getVisibility() == View.VISIBLE);
            launch.findViewById(R.id.preview).performClick();
            await(() -> launch.findViewById(R.id.preview_panel).getVisibility() == View.VISIBLE);
            choose(launch, Review.Mode.CHAT);
            assertEquals(View.GONE, launch.findViewById(R.id.preview_panel).getVisibility());
            assertEquals("Я незнаю ответа.", field.getText().toString());
            field.setText("я не знаю ответа");
            await(() -> launch.getString(R.string.clean).contentEquals(status.getText()));
            assertEquals(0, issues.getChildCount());
        } finally {
            activity.pause().stop().destroy();
        }
    }

    @Test public void shareAndSelection() {
        String text = "😊 Я незнаю ответа.";
        Intent send = new Intent(Intent.ACTION_SEND).setType("text/plain")
                .putExtra(Intent.EXTRA_TEXT, text);
        var shared = Robolectric.buildActivity(MainActivity.class, send).setup();
        try {
            EditText editor = shared.get().findViewById(R.id.editor);
            assertEquals(text, editor.getText().toString());
            assertEquals(View.GONE, shared.get().findViewById(R.id.return_text).getVisibility());
        } finally {
            shared.pause().stop().destroy();
        }
        for (boolean readOnly : new boolean[] {true, false}) {
            Intent select = new Intent(Intent.ACTION_PROCESS_TEXT).setType("text/plain")
                    .putExtra(Intent.EXTRA_PROCESS_TEXT, text)
                    .putExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, readOnly);
            var selected = Robolectric.buildActivity(MainActivity.class, select);
            MainActivity activity = selected.get();
            var shadow = Shadows.shadowOf(activity);
            shadow.setCallingActivity(new ComponentName("example.editor", "example.editor.Note"));
            selected.setup();
            try {
                EditText editor = activity.findViewById(R.id.editor);
                assertEquals(text, editor.getText().toString());
                View replace = activity.findViewById(R.id.return_text);
                assertEquals(readOnly ? View.GONE : View.VISIBLE, replace.getVisibility());
                assertFalse(replace.isEnabled());
                editor.setText("Другая фраза.");
                assertEquals(!readOnly, replace.isEnabled());
                if (!readOnly) {
                    replace.performClick();
                    assertEquals(Activity.RESULT_OK, shadow.getResultCode());
                    assertEquals("Другая фраза.",
                            shadow.getResultIntent().getStringExtra(Intent.EXTRA_PROCESS_TEXT));
                }
            } finally {
                selected.pause().stop().destroy();
            }
        }
    }
}
