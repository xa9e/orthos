package org.orthos.proofreader;

import android.app.Application;
import android.content.ContentResolver;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;

/** One dictionary for the editor and the system service in this process. */
public class OrthosApplication extends Application {
    enum State { OPENING, MISSING, IMPORTING, NO_SPACE, BAD_PACK, DAMAGED, ENGINE_MISSING, READY }

    private final Handler main = new Handler(Looper.getMainLooper());
    private final ArrayList<Runnable> observers = new ArrayList<>();
    // Read and written only on the main thread, including during rotation.
    private State state = State.OPENING;
    private int percent;

    @Override public void onCreate() {
        super.onCreate();
        // Also runs on cold starts initiated by Android's text service, without
        // launching the activity. A request before readiness gets a neutral reply.
        worker(null);
    }

    State state() { return state; }
    int percent() { return percent; }

    void observe(Runnable observer) {
        observers.add(observer);
        observer.run();
    }

    void forget(Runnable observer) {
        observers.remove(observer);
    }

    private void publish(State next, int progress) {
        state = next;
        percent = progress;
        for (Runnable observer : observers) observer.run();
    }

    void importFromPicker(Uri source) {
        if (state != State.MISSING && state != State.BAD_PACK && state != State.NO_SPACE) return;
        if (source == null || !ContentResolver.SCHEME_CONTENT.equals(source.getScheme())) {
            publish(State.BAD_PACK, 0);
            return;
        }
        publish(State.IMPORTING, 0);
        worker(source);
    }

    private void worker(Uri source) {
        new Thread(() -> {
            State result = load(source);
            main.post(() -> publish(result, 0));
        }, "Orthos-OpenCorpora").start();
    }

    private State load(Uri source) {
        try {
            File root = getNoBackupFilesDir();
            if (root == null) return State.NO_SPACE;
            File cache = MorphPack.cache(root);
            if (source != null) {
                if (!MorphPack.hasSpace(root)) return State.NO_SPACE;
                try (InputStream input = getContentResolver().openInputStream(source)) {
                    if (input == null) return State.BAD_PACK;
                    MorphPack.install(root, input, percent ->
                            main.post(() -> publish(State.IMPORTING, percent)));
                }
            }
            if (!cache.getParentFile().exists()) return State.MISSING;
            return NativeProofreader.openDictionary(cache.getAbsolutePath()) ? State.READY : State.DAMAGED;
        } catch (LinkageError missing) {
            return State.ENGINE_MISSING;
        } catch (IOException | RuntimeException rejected) {
            return source == null ? State.DAMAGED : State.BAD_PACK;
        }
    }
}
