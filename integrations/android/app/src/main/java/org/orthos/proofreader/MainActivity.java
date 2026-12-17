package org.orthos.proofreader;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.PersistableBundle;
import android.text.Editable;
import android.text.InputFilter;
import android.text.TextWatcher;
import android.view.View;
import android.view.WindowInsets;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

public final class MainActivity extends Activity {
    // Leave room in the saved-state Binder transaction, even with a full undo snapshot.
    private static final int MAX_DRAFT = 65_536;
    private static final int PAGE = 8;
    private static final int PICK_DICTIONARY = 42;
    private final Runnable dictionaryObserver = this::renderDictionary;
    private OrthosApplication app;
    private boolean dictionaryReady;

    private final ReviewWorker jobs = new ReviewWorker();
    private SystemChecker systemChecker;
    private ProofEditor editor;
    private Review.Mode profile = Review.Mode.CHAT;
    private TextView status;
    private LinearLayout issues;
    private Button preview;
    private Button check;
    private ScrollView scroll;
    private boolean external;
    private String returnOriginal;
    private Review review;
    private String fixed;
    private String undo;
    private boolean restorePreview;

    @Override protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        setResult(RESULT_CANCELED);
        setContentView(R.layout.activity_main);
        editor = findViewById(R.id.editor);
        issues = findViewById(R.id.issues);
        status = findViewById(R.id.status);
        check = findViewById(R.id.check);
        preview = findViewById(R.id.preview);
        scroll = findViewById(R.id.scroll);
        adaptWindow();
        app = (OrthosApplication) getApplication();
        String configuredLink = getString(R.string.dictionary_download_url);
        boolean direct = !configuredLink.isEmpty();
        Button download = findViewById(R.id.dictionary_download);
        download.setText(direct ? R.string.dictionary_download : R.string.dictionary_release);
        download.setOnClickListener(v -> openDictionaryLink(
                direct ? configuredLink : getString(R.string.dictionary_release_url)));
        findViewById(R.id.dictionary_pick).setOnClickListener(v -> pickDictionary());

        String incoming = readIncoming();
        if (external) {
            show(R.id.setup, false);
            show(R.id.setup_limit, false);
            TextView note = findViewById(R.id.return_note);
            note.setText(returnOriginal == null ? R.string.copy_note : R.string.return_note);
            note.setVisibility(View.VISIBLE);
        } else {
            systemChecker = new SystemChecker(this);
        }

        // Reject oversized paste as a unit instead of silently accepting a prefix.
        editor.setFilters(new InputFilter[]{(source, start, end, dest, left, right) -> {
            if (dest.length() - (right - left) + (end - start) <= MAX_DRAFT) return null;
            toast(R.string.too_large);
            return dest.subSequence(left, right);
        }});
        if (saved != null) {
            editor.setText(saved.getString("text", ""));
            editor.setSelection(saved.getInt("start"), saved.getInt("end"));
            // Pre-chat releases stored a boolean. A new session always opens in chat mode.
            profile = Review.Mode.restore(saved.getString("profile"));
            undo = saved.getString("undo");
            restorePreview = saved.containsKey("profile") && saved.getBoolean("preview");
        } else {
            editor.setText(incoming);
        }
        editor.onInspect(issue -> {
            TextView inspector = findViewById(R.id.inspector);
            inspector.setVisibility(issue == null ? View.GONE : View.VISIBLE);
            if (issue != null) inspector.setText(label(issue) + "\n" + description(issue));
            bindSuggestion(findViewById(R.id.apply_selected), findViewById(R.id.selected_choices),
                    review, issue);
        });
        editor.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                undo = null;
                restorePreview = false;
                changed();
            }
        });
        renderProfile();
        findViewById(R.id.profile).setOnClickListener(v -> chooseProfile());
        check.setOnClickListener(v -> {
            hideKeyboard();
            checkNow();
        });
        findViewById(R.id.demo).setOnClickListener(v -> {
            if (editor.length() == 0) editor.setText(R.string.demo_text);
        });
        findViewById(R.id.copy).setOnClickListener(v -> copy());
        findViewById(R.id.show_more).setOnClickListener(v -> showMore());
        findViewById(R.id.return_text).setOnClickListener(v -> returnText());
        preview.setOnClickListener(v -> previewFix());
        findViewById(R.id.apply).setOnClickListener(v -> {
            if (fixed == null || review == null || !review.source.contentEquals(editor.getText())) return;
            String before = review.source;
            editor.setText(fixed);
            rememberEdit(before);
        });
        findViewById(R.id.dismiss).setOnClickListener(v -> {
            closePreview();
            reveal(editor);
        });
        findViewById(R.id.undo).setOnClickListener(v -> {
            if (undo == null) return;
            editor.setText(undo);
            toast(R.string.undone);
            reveal(editor);
        });
        changed();
    }

    private void openDictionaryLink(String address) {
        // Explicit tap only. Never add the current draft, a picker URI or credentials.
        // Do not query for a browser beforehand: package visibility can hide it.
        Intent view = new Intent(Intent.ACTION_VIEW, Uri.parse(address))
                .addCategory(Intent.CATEGORY_BROWSABLE);
        try {
            startActivity(view);
        } catch (ActivityNotFoundException | SecurityException unavailable) {
            new AlertDialog.Builder(this)
                    .setTitle(R.string.dictionary_browser_missing)
                    .setMessage(R.string.dictionary_link_copy_help)
                    .setNegativeButton(android.R.string.cancel, null)
                    .setPositiveButton(R.string.dictionary_link_copy, (dialog, which) ->
                            copyText(R.string.dictionary_title, address,
                                    R.string.dictionary_link_copied, R.string.dictionary_link_copy_failed))
                    .show();
        }
    }

    private void pickDictionary() {
        Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .putExtra(Intent.EXTRA_LOCAL_ONLY, true)
                .setType("*/*")
                .putExtra(Intent.EXTRA_MIME_TYPES, new String[]{
                        "application/zip", "application/x-zip-compressed", "application/octet-stream"});
        try {
            startActivityForResult(picker, PICK_DICTIONARY);
        } catch (RuntimeException unavailable) {
            toast(R.string.dictionary_picker_missing);
        }
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        // Never import via an exported SEND/PROCESS_TEXT intent, only a result
        // of the local document picker opened by the user.
        if (request == PICK_DICTIONARY && result == RESULT_OK && data != null) {
            app.importFromPicker(data.getData());
        }
    }

    private void renderDictionary() {
        OrthosApplication.State state = app.state();
        boolean ready = state == OrthosApplication.State.READY;
        show(R.id.dictionary, !ready);
        show(R.id.setup, ready && !external);
        show(R.id.setup_limit, ready && !external);
        if (ready) {
            if (!dictionaryReady) {
                dictionaryReady = true;
                changed();
                if (systemChecker != null) systemChecker.refresh();
            }
            return;
        }
        boolean importing = state == OrthosApplication.State.IMPORTING;
        boolean canPick = state == OrthosApplication.State.MISSING
                || state == OrthosApplication.State.NO_SPACE || state == OrthosApplication.State.BAD_PACK;
        show(R.id.dictionary_cost, canPick);
        show(R.id.dictionary_download, canPick);
        show(R.id.dictionary_pick, canPick);
        show(R.id.dictionary_progress, importing);
        TextView body = findViewById(R.id.dictionary_body);
        if (importing) {
            ((ProgressBar) findViewById(R.id.dictionary_progress)).setProgress(app.percent());
            body.setText(getString(R.string.dictionary_installing, app.percent()));
        } else {
            int message;
            switch (state) {
                case MISSING:
                    message = getString(R.string.dictionary_download_url).isEmpty()
                            ? R.string.dictionary_release_intro : R.string.dictionary_intro;
                    break;
                case NO_SPACE: message = R.string.dictionary_space; break;
                case BAD_PACK: message = R.string.dictionary_invalid; break;
                case DAMAGED: message = R.string.dictionary_damaged; break;
                case ENGINE_MISSING: message = R.string.engine_missing; break;
                default: message = R.string.dictionary_opening; break;
            }
            body.setText(message);
        }
    }

    private void renderProfile() {
        Button button = findViewById(R.id.profile);
        String name = getResources().getStringArray(R.array.profiles)[profile.ordinal()];
        button.setText(getString(R.string.profile_label, name));
        TextView note = findViewById(R.id.profile_note);
        note.setText(profile == Review.Mode.CHAT ? R.string.chat_note
                : profile == Review.Mode.DOCUMENT ? R.string.document_note : R.string.strict_note);
    }

    private void chooseProfile() {
        new AlertDialog.Builder(this)
                .setTitle(R.string.choose_profile)
                .setSingleChoiceItems(R.array.profiles, profile.ordinal(), (dialog, index) -> {
                    dialog.dismiss();
                    Review.Mode next = Review.Mode.values()[index];
                    if (next == profile) return;
                    profile = next;
                    renderProfile();
                    // Invalidate marks, preview and any late result from the previous profile.
                    restorePreview = false;
                    changed();
                })
                .setNegativeButton(android.R.string.cancel, null)
                .show();
    }

    private void adaptWindow() {
        if (Build.VERSION.SDK_INT >= 31) {
            scroll.setOnApplyWindowInsetsListener((view, window) -> {
                if (Build.VERSION.SDK_INT >= 35) {
                    Insets insets = window.getInsets(WindowInsets.Type.systemBars()
                            | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                    view.setPadding(insets.left, insets.top, insets.right, insets.bottom);
                }
                boolean suppressed = false;
                if (editor.hasFocus() && window.isVisible(WindowInsets.Type.ime())) {
                    try {
                        InputMethodManager ime = getSystemService(InputMethodManager.class);
                        suppressed = ime != null && ime.isInputMethodSuppressingSpellChecker();
                    } catch (RuntimeException unavailable) {
                        // A vendor may not expose the current keyboard session.
                    }
                }
                show(R.id.ime_warning, suppressed);
                return window;
            });
            scroll.requestApplyInsets();
        }
        float density = getResources().getDisplayMetrics().density;
        findViewById(R.id.content).addOnLayoutChangeListener((view, l, t, r, b, ol, ot, or, ob) -> {
            int side = Math.max(Math.round(20 * density), (r - l - Math.round(680 * density)) / 2);
            if (view.getPaddingLeft() != side) {
                view.setPadding(side, view.getPaddingTop(), side, view.getPaddingBottom());
            }
        });
        Configuration config = getResources().getConfiguration();
        if (config.screenWidthDp < 350 || config.fontScale > 1.2f) {
            show(R.id.subtitle, false);
            LinearLayout actions = findViewById(R.id.actions);
            actions.setOrientation(LinearLayout.VERTICAL);
            for (int i = 0; i < actions.getChildCount(); i++) {
                actions.getChildAt(i).setLayoutParams(new LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
            }
        }
    }

    private String readIncoming() {
        Intent intent = getIntent();
        boolean processing = Intent.ACTION_PROCESS_TEXT.equals(intent.getAction());
        external = processing || Intent.ACTION_SEND.equals(intent.getAction());
        if (!external) return "";
        try {
            CharSequence text = intent.getCharSequenceExtra(
                    processing ? Intent.EXTRA_PROCESS_TEXT : Intent.EXTRA_TEXT);
            if (!processing && text == null && intent.getClipData() != null
                    && intent.getClipData().getItemCount() == 1) {
                // Only plain content explicitly shared with the Activity. Never dereference a URI.
                text = intent.getClipData().getItemAt(0).getText();
            }
            if (text == null || text.length() == 0 || text.length() > MAX_DRAFT) {
                toast(text != null && text.length() > MAX_DRAFT ? R.string.too_large : R.string.missing);
                return "";
            }
            String plain = text.toString();
            if (processing && getCallingActivity() != null
                    && !intent.getBooleanExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, true)) {
                returnOriginal = plain;
            }
            return plain;
        } catch (RuntimeException malformed) {
            toast(R.string.missing);
            return "";
        }
    }

    private void returnText() {
        String text = editor.getText().toString();
        if (returnOriginal == null || text.isEmpty() || returnOriginal.equals(text) || fixed != null) return;
        setResult(RESULT_OK, new Intent().putExtra(Intent.EXTRA_PROCESS_TEXT, text));
        finish();
    }

    private void copy() {
        copyText(R.string.app_name, editor.getText().toString(), R.string.copied, R.string.copy_failed);
    }

    private void copyText(int label, String text, int success, int failure) {
        try {
            ClipData clip = ClipData.newPlainText(getString(label), text);
            if (Build.VERSION.SDK_INT >= 33) {
                PersistableBundle extras = new PersistableBundle();
                extras.putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true);
                clip.getDescription().setExtras(extras);
            }
            getSystemService(ClipboardManager.class).setPrimaryClip(clip);
            if (Build.VERSION.SDK_INT < 33) toast(success);
        } catch (RuntimeException unavailable) {
            toast(failure);
        }
    }

    private void changed() {
        jobs.cancel();
        review = null;
        closePreview();
        issues.removeAllViews();
        show(R.id.show_more, false);
        editor.clearMarks();
        int length = editor.length();
        boolean ready = dictionaryReady && length > 0 && length <= Review.LIMIT;
        show(R.id.demo, dictionaryReady && !external && length == 0);
        show(R.id.undo, undo != null);
        show(R.id.return_text, returnOriginal != null);
        findViewById(R.id.return_text).setEnabled(returnOriginal != null && length > 0
                && !returnOriginal.contentEquals(editor.getText()));
        findViewById(R.id.copy).setEnabled(length > 0);
        check.setEnabled(ready);
        TextView counter = findViewById(R.id.count);
        counter.setText(getString(R.string.count, length, Review.LIMIT));
        counter.setTextColor(getColor(length > Review.LIMIT ? R.color.alert : R.color.muted));
        if (length > Review.LIMIT) {
            message(getString(R.string.too_long, Review.LIMIT), true);
        } else {
            status.setVisibility(View.GONE);
            if (ready) jobs.debounce(this::checkNow);
        }
    }

    private void checkNow() {
        String source = editor.getText().toString();
        Review.Mode mode = profile;
        if (!dictionaryReady || source.isEmpty() || source.length() > Review.LIMIT) return;
        check.setEnabled(false);
        review = null;
        closePreview();
        issues.removeAllViews();
        show(R.id.show_more, false);
        editor.clearMarks();
        message(getString(R.string.running), false);
        jobs.submit(() -> Review.check(source, mode), result -> {
            check.setEnabled(true);
            review = result;
            editor.showMarks(review);
            if (review.total == 0) message(getString(R.string.clean), false);
            else if (review.truncated) {
                message(getString(R.string.truncated, review.issues.length, review.total), false);
            } else message(getString(R.string.issues, review.total), false);
            showMore();
            show(R.id.preview, review.canFix);
            if (restorePreview && review.canFix) previewFix();
            restorePreview = false;
        }, unavailable -> {
            check.setEnabled(true);
            message(getString(unavailable ? R.string.engine_missing : R.string.failed), true);
        });
    }

    private void previewFix() {
        Review snapshot = review;
        if (snapshot == null || !snapshot.canFix) return;
        hideKeyboard();
        check.setEnabled(false);
        preview.setText(R.string.running);
        preview.setEnabled(false);
        jobs.submit(snapshot::preview, result -> {
            check.setEnabled(true);
            preview.setText(R.string.preview);
            preview.setEnabled(true);
            show(R.id.preview, false);
            if (result.equals(snapshot.source)) {
                message(getString(R.string.preview_none), false);
                return;
            }
            fixed = result;
            TextView output = findViewById(R.id.preview_text);
            output.setText(fixed);
            show(R.id.preview_panel, true);
            show(R.id.return_text, false);
            reveal(findViewById(R.id.preview_panel));
        }, unavailable -> {
            closePreview();
            check.setEnabled(true);
            message(getString(unavailable ? R.string.engine_missing : R.string.preview_failed), true);
        });
    }

    private void closePreview() {
        if (fixed != null) {
            fixed = null;
            ((TextView) findViewById(R.id.preview_text)).setText("");
        }
        show(R.id.preview_panel, false);
        show(R.id.return_text, returnOriginal != null);
        preview.setEnabled(true);
        preview.setText(R.string.preview);
        show(R.id.preview, review != null && review.canFix);
    }

    private String label(Review.Issue issue) {
        String before = Review.Issue.visible(issue.fragment);
        if (issue.replacement == null) {
            return before.isEmpty() ? getString(R.string.at_position, issue.start + 1)
                    : getString(R.string.quote, before);
        }
        String after = Review.Issue.visible(issue.replacement);
        if (before.isEmpty()) return getString(R.string.insert, after);
        if (after.isEmpty()) return getString(R.string.delete, before);
        return getString(R.string.to, before, after);
    }

    private void rememberEdit(String before) {
        // TextWatcher has already dropped stale marks, preview and undo state.
        undo = before;
        show(R.id.undo, true);
        reveal(editor);
    }

    private String description(Review.Issue issue) {
        return issue.choices.length == 2 ? getString(R.string.did_you_mean) : issue.message;
    }

    private void accept(Review snapshot, Review.Issue issue, String replacement) {
        // Exact revision, not merely equal text after undo or a profile change.
        if (snapshot != review || snapshot.mode != profile
                || !snapshot.source.contentEquals(editor.getText())) return;
        editor.getText().replace(issue.start, issue.end, replacement);
        editor.setSelection(issue.start + replacement.length());
        rememberEdit(snapshot.source);
    }

    private void bindSuggestion(Button button, LinearLayout choices,
                                Review snapshot, Review.Issue issue) {
        boolean live = snapshot != null && !snapshot.truncated && issue != null;
        boolean single = live && issue.replacement != null;
        button.setVisibility(single ? View.VISIBLE : View.GONE);
        button.setContentDescription(single ? getString(R.string.apply_one_label, label(issue)) : null);
        button.setOnClickListener(single ? v -> accept(snapshot, issue, issue.replacement) : null);
        choices.removeAllViews();
        boolean pair = live && issue.choices.length == 2;
        choices.setVisibility(pair ? View.VISIBLE : View.GONE);
        if (!pair) return;
        // Same visual weight, no preselected candidate. Stack on narrow screens.
        for (String value : issue.choices) {
            Button option = new Button(this);
            option.setSaveEnabled(false);
            option.setText(value);
            option.setContentDescription(getString(R.string.use_choice, issue.fragment, value));
            option.setOnClickListener(v -> {
                if (option.getParent() == choices) accept(snapshot, issue, value);
            });
            choices.addView(option, LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
        }
    }

    private void showMore() {
        Review snapshot = review;
        if (snapshot == null) return;
        int from = issues.getChildCount();
        int until = Math.min(snapshot.issues.length, from + PAGE);
        for (int i = from; i < until; i++) {
            Review.Issue issue = snapshot.issues[i];
            View card = getLayoutInflater().inflate(R.layout.issue, issues, false);
            ((TextView) card.findViewById(R.id.fragment)).setText(label(issue));
            ((TextView) card.findViewById(R.id.message)).setText(description(issue));
            bindSuggestion(card.findViewById(R.id.apply_one), card.findViewById(R.id.choices),
                    snapshot, issue);
            card.setOnClickListener(v -> {
                if (snapshot != review) return;
                editor.requestFocus();
                editor.setSelection(issue.start, issue.end);
                reveal(editor);
            });
            issues.addView(card);
        }
        show(R.id.show_more, until < snapshot.issues.length);
    }

    private void message(String text, boolean error) {
        status.setVisibility(View.VISIBLE);
        status.setTextColor(getColor(error ? R.color.alert : R.color.ink));
        status.setText(text);
    }

    private void toast(int id) {
        Toast.makeText(this, id, Toast.LENGTH_LONG).show();
    }

    private void show(int id, boolean visible) {
        findViewById(id).setVisibility(visible ? View.VISIBLE : View.GONE);
    }

    private void reveal(View target) {
        scroll.post(() -> {
            if (target.isShown()) scroll.smoothScrollTo(0, target.getTop());
        });
    }

    private void hideKeyboard() {
        InputMethodManager ime = getSystemService(InputMethodManager.class);
        if (ime != null) ime.hideSoftInputFromWindow(editor.getWindowToken(), 0);
    }

    @Override protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putString("text", editor.getText().toString());
        out.putInt("start", Math.max(0, editor.getSelectionStart()));
        out.putInt("end", Math.max(0, editor.getSelectionEnd()));
        out.putString("profile", profile.name());
        out.putBoolean("preview", fixed != null);
        out.putString("undo", undo);
    }

    @Override protected void onStart() {
        super.onStart();
        app.observe(dictionaryObserver);
    }

    @Override protected void onResume() {
        super.onResume();
        if (dictionaryReady && systemChecker != null) systemChecker.refresh();
    }

    @Override protected void onStop() {
        app.forget(dictionaryObserver);
        if (systemChecker != null) systemChecker.stop();
        super.onStop();
    }

    @Override protected void onDestroy() {
        jobs.close();
        super.onDestroy();
    }
}
