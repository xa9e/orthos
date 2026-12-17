package org.orthos.proofreader;

import android.annotation.TargetApi;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.os.Build;
import android.provider.Settings;
import android.view.View;
import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SpellCheckerInfo;
import android.view.textservice.SpellCheckerSession;
import android.view.textservice.SuggestionsInfo;
import android.view.textservice.TextInfo;
import android.view.textservice.TextServicesManager;
import android.widget.Button;
import android.widget.TextView;
import android.widget.Toast;

import java.util.Locale;

/** Connection card. Only Android's own settings can change the selected text service. */
final class SystemChecker {
    private enum State { ACTIVE, INACTIVE, UNKNOWN }

    private final Activity activity;
    private final TextView title;
    private final TextView body;
    private final TextView feedback;
    private final Button test;
    private Probe probe;

    SystemChecker(Activity activity) {
        this.activity = activity;
        title = activity.findViewById(R.id.setup_title);
        body = activity.findViewById(R.id.setup_body);
        feedback = activity.findViewById(R.id.service_feedback);
        test = activity.findViewById(R.id.test_service);
        activity.findViewById(R.id.settings).setOnClickListener(v -> openSettings());
        test.setOnClickListener(v -> {
            if (Build.VERSION.SDK_INT >= 31 && state() == State.ACTIVE) {
                stop();
                probe = new Probe();
                probe.start();
            } else {
                refresh();
            }
        });
    }

    private void openSettings() {
        // This exported AOSP activity has no public Settings.ACTION_* equivalent.
        Intent direct = new Intent(Intent.ACTION_MAIN).setClassName("com.android.settings",
                "com.android.settings.Settings$SpellCheckersSettingsActivity");
        try {
            activity.startActivity(direct);
        } catch (ActivityNotFoundException | SecurityException e) {
            try {
                activity.startActivity(new Intent(Settings.ACTION_SETTINGS));
                Toast.makeText(activity, R.string.settings_fallback, Toast.LENGTH_LONG).show();
            } catch (ActivityNotFoundException | SecurityException ignored) {
                Toast.makeText(activity, R.string.settings_missing, Toast.LENGTH_LONG).show();
            }
        }
    }

    private State state() {
        if (Build.VERSION.SDK_INT < 31) return State.UNKNOWN;
        try {
            TextServicesManager manager = activity.getSystemService(TextServicesManager.class);
            if (manager == null) return State.UNKNOWN;
            if (!manager.isSpellCheckerEnabled()) return State.INACTIVE;
            SpellCheckerInfo info = manager.getCurrentSpellCheckerInfo();
            return info != null && activity.getPackageName().equals(info.getPackageName())
                    ? State.ACTIVE : State.INACTIVE;
        } catch (RuntimeException unavailable) {
            // Some managed profiles and vendor builds restrict access to this service.
            return State.UNKNOWN;
        }
    }

    void refresh() {
        State status = state();
        boolean active = status == State.ACTIVE;
        title.setText(active ? R.string.setup_active : R.string.setup_title);
        body.setText(active ? R.string.setup_active_body : R.string.setup_body);
        activity.findViewById(R.id.setup_unknown)
                .setVisibility(status == State.UNKNOWN ? View.VISIBLE : View.GONE);
        test.setVisibility(active ? View.VISIBLE : View.GONE);
        if (!active) {
            stop();
            feedback.setVisibility(View.GONE);
        }
    }

    void stop() {
        Probe current = probe;
        probe = null;
        if (current != null) {
            current.close();
            test.setEnabled(true);
            feedback.setVisibility(View.GONE);
        }
    }

    /** Test the actual Android connection, never the editor or a native shortcut. */
    @TargetApi(31)
    private final class Probe implements SpellCheckerSession.SpellCheckerSessionListener {
        private static final int FLAGS = SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO
                | SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
        private final Runnable timeout = () -> finish(false);
        private SpellCheckerSession session;

        void start() {
            feedback.setText(R.string.test_wait);
            feedback.setVisibility(View.VISIBLE);
            test.setEnabled(false);
            try {
                TextServicesManager manager = activity.getSystemService(TextServicesManager.class);
                SpellCheckerSession.SpellCheckerSessionParams params =
                        new SpellCheckerSession.SpellCheckerSessionParams.Builder()
                                .setLocale(new Locale("ru", "RU"))
                                .setShouldReferToSpellCheckerLanguageSettings(false)
                                .setSupportedAttributes(FLAGS)
                                .build();
                if (manager != null) {
                    session = manager.newSpellCheckerSession(params, activity.getMainExecutor(), this);
                }
                if (session == null) {
                    finish(false);
                    return;
                }
                // A service switch can race this call. Never send editor contents.
                TextInfo sample = new TextInfo(activity.getString(R.string.test_phrase));
                test.postDelayed(timeout, 7000);
                session.getSentenceSuggestions(new TextInfo[]{sample}, 3);
            } catch (RuntimeException unavailable) {
                finish(false);
            }
        }

        @Override public void onGetSentenceSuggestions(SentenceSuggestionsInfo[] results) {
            if (probe != this) return;
            if (results != null) {
                for (SentenceSuggestionsInfo sentence : results) {
                    if (sentence == null) continue;
                    for (int i = 0; i < sentence.getSuggestionsCount(); i++) {
                        SuggestionsInfo mark = sentence.getSuggestionsInfoAt(i);
                        // Exact UTF-16 range of «незнаю» in the fixed sample.
                        if (mark != null && (mark.getSuggestionsAttributes() & FLAGS) != 0
                                && sentence.getOffsetAt(i) == 2 && sentence.getLengthAt(i) == 6) {
                            finish(true);
                            return;
                        }
                    }
                }
            }
            finish(false);
        }

        @Override public void onGetSuggestions(SuggestionsInfo[] ignored) {
            // Only sentence responses carry offsets for this check.
        }

        private void finish(boolean hit) {
            if (probe != this) return;
            stop();
            refresh();
            if (test.getVisibility() == View.VISIBLE) {
                feedback.setVisibility(View.VISIBLE);
                feedback.setText(hit ? R.string.test_passed : R.string.test_failed);
            }
        }

        private void close() {
            test.removeCallbacks(timeout);
            if (session != null) {
                try {
                    session.close();
                } catch (RuntimeException disconnected) {
                    // An interrupted system service has nothing further to close.
                }
                session = null;
            }
        }
    }
}
