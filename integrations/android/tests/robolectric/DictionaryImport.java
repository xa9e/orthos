package org.orthos.proofreader;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Looper;
import android.view.View;
import android.widget.EditText;

import java.io.FileInputStream;
import java.time.Duration;
import java.util.function.BooleanSupplier;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.Shadows;
import org.robolectric.annotation.Config;

import static org.junit.Assert.*;

/** Optional, separate process: real picked ZIP, app storage, rotation, then live JNI. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = {26, 35, 36})
public class DictionaryImport {
    private static void await(BooleanSupplier done) throws Exception {
        for (int i = 0; i < 6000; i++) {
            Shadows.shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(50));
            if (done.getAsBoolean()) return;
            Thread.sleep(10);
        }
        fail("Dictionary setup did not complete");
    }

    @Test public void pickerToLiveEditor() throws Exception {
        OrthosApplication app = (OrthosApplication) RuntimeEnvironment.getApplication();
        await(() -> app.state() != OrthosApplication.State.OPENING);
        assertEquals(OrthosApplication.State.MISSING, app.state());
        Uri uri = Uri.parse("content://local.documents/orthos-opencorpora-v2.zip");
        var controller = Robolectric.buildActivity(MainActivity.class).setup();
        try (FileInputStream stream = new FileInputStream(System.getProperty("orthos.test.pack"))) {
            Shadows.shadowOf(app.getContentResolver()).registerInputStream(uri, stream);
            MainActivity first = controller.get();
            ((EditText) first.findViewById(R.id.editor)).setText("я незнаю");
            first.findViewById(R.id.dictionary_pick).performClick();
            var picker = Shadows.shadowOf(first).getNextStartedActivityForResult();
            first.onActivityResult(picker.requestCode, Activity.RESULT_OK, new Intent().setData(uri));
            assertEquals(OrthosApplication.State.IMPORTING, app.state());
            assertEquals(View.GONE, first.findViewById(R.id.dictionary_download).getVisibility());
            controller.recreate();
            MainActivity next = controller.get();
            await(() -> app.state() != OrthosApplication.State.IMPORTING);
            assertEquals(OrthosApplication.State.READY, app.state());
            assertEquals(View.GONE, next.findViewById(R.id.dictionary).getVisibility());
            assertFalse(next.findViewById(R.id.dictionary_download).isShown());
            assertEquals(View.VISIBLE, next.findViewById(R.id.setup).getVisibility());
            await(() -> next.findViewById(R.id.preview).getVisibility() == View.VISIBLE);
            EditText text = next.findViewById(R.id.editor);
            assertEquals("я незнаю", text.getText().toString());
            next.findViewById(R.id.preview).performClick();
            await(() -> next.findViewById(R.id.preview_panel).getVisibility() == View.VISIBLE);
            next.findViewById(R.id.apply).performClick();
            assertEquals("я не знаю", text.getText().toString());

            // This non-alias correction needs the freshly imported full index.
            // The preview is not a way to accept review-only suggestions.
            text.setText("👋 я отослал докумнеты");
            await(() -> next.findViewById(R.id.apply_one) != null);
            assertEquals(View.GONE, next.findViewById(R.id.preview).getVisibility());
            View accept = next.findViewById(R.id.apply_one);
            assertEquals(View.VISIBLE, accept.getVisibility());
            accept.performClick();
            assertEquals("👋 я отослал документы", text.getText().toString());
        } finally {
            controller.pause().stop().destroy();
        }
    }
}
