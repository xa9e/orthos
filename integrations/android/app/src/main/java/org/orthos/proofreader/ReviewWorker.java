package org.orthos.proofreader;

import android.os.Handler;
import android.os.Looper;

import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.Future;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

import org.json.JSONException;

/** Main-thread owner. A native check may finish late; only the latest request can publish. */
final class ReviewWorker {
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ThreadPoolExecutor worker = new ThreadPoolExecutor(
            1, 1, 15, TimeUnit.SECONDS, new ArrayBlockingQueue<>(1),
            new ThreadPoolExecutor.DiscardOldestPolicy());
    private Future<?> work;
    private int generation;

    ReviewWorker() {
        worker.allowCoreThreadTimeOut(true);
    }

    interface Task<T> {
        T run() throws JSONException;
    }

    void cancel() {
        generation++;
        main.removeCallbacksAndMessages(null);
        if (work != null) work.cancel(false);
    }

    void debounce(Runnable start) {
        main.postDelayed(start, 450);
    }

    <T> void submit(Task<T> task, Consumer<T> onDone, Consumer<Boolean> onError) {
        cancel();
        int token = generation;
        work = worker.submit(() -> {
            try {
                T result = task.run();
                publish(token, () -> onDone.accept(result));
            } catch (JSONException | RuntimeException rejected) {
                publish(token, () -> onError.accept(false));
            } catch (LinkageError unavailable) {
                publish(token, () -> onError.accept(true));
            }
        });
    }

    private void publish(int token, Runnable callback) {
        main.post(() -> {
            if (generation == token) callback.run();
        });
    }

    void close() {
        cancel();
        worker.shutdownNow();
    }
}
