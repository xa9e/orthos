package org.orthos.proofreader;

import android.view.textservice.SentenceSuggestionsInfo;
import android.view.textservice.SuggestionsInfo;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.util.Arrays;
import java.util.Locale;
import org.json.JSONObject;

/** Linux host fixture. Time the service's accepted request path, without Binder or a display. */
public final class ServiceBench {
    private static final ThreadMXBean THREAD = ManagementFactory.getThreadMXBean();
    private static final int FLAGS = SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_TYPO
            | SuggestionsInfo.RESULT_ATTR_LOOKS_LIKE_GRAMMAR_ERROR;
    private static final String[] CHAT = {
            "я не знаю", "незнаю", "если подумать обстрактно", "заберу через 10 минут",
            "📍 я незнаю где встречаемся", "сабака", "как у тебя дела",
            "взял с собой зарядку и наушники, буду около восьми",
            "всё ок 👍", "не забудь отправить документ до обеда"
    };
    private static final String PARAGRAPH = "Вчера мы пошли гулять в парк. Там было много людей. "
            + "После обеда я встретил друга и мы поговорили про отпуск. ";

    // Never feed user text to the benchmark. Keep this mix separate so the
    // original CHAT and churn timings remain comparable across versions.
    private static void reviewMix() throws Exception {
        run("letter", 200, "этот олгоритм", "новые розработчики", "я отослал докумнеты",
                "важное обстоятелство");
        run("particle", 200, "ты сможешли", "ответишьли ты", "я ответилбы", "мы проверилибы");
        run("dative", 200, "согласно приказа", "вопреки прогнозов",
                "согласно трудовому кодекса", "вопреки общим ожиданий");
        run("keyboard", 200, "новая прлграмма работает", "моя клавратура",
                "заседагие перенесли", "я отправил докцменты");
        run("keyboard_choices", 100, "наьираемого", "проверка наьираемого текста");
        run("keyboard_context", 200, "он пишкт", "они пишкт", "она пишкт", "🙂 они пишкт");
        run("keyboard_context_controls", 200, "он пишет", "они пишут", "пишкт", "@пишкт");
        run("keyboard_controls", 200, "набираемого", "натираемого",
                "@прлграмма", "клавратура.txt");
        run("isolated", 200, true, "олгоритм", "докумнеты", "неотвечаеш", "докумен");
        run("incomplete", 200, "я отослал докум", "ты сможе", "неотвечаеш", "давай провер",
                "нам понадоб", "давай провери", "как работает олгор", "а при каких обстоятел");
        snapshot("after_review");
        // Compare the new paths to the same requests on pre-0.7 JNI builds.
        // Count requests with a candidate, not the number of alternatives.
        run("missing", 200, "отделние", "тренровку", "🧑‍💻 отделние", "я пропустил тренровку");
        run("extra", 200, "докуимент", "фотогрфафию", "я отослал докуимент", "пришли фотогрфафию");
        run("transpose", 200, "ворпос", "миунт", "у меня ворпос", "через пять миунт");
        run("repeats", 200, "спасиибо", "супеер", "классс", "демократтия");
        snapshot("after_single_edits");
        // Distinct unknowns stress candidate lookup instead of warm hits.
        int max = SpellReview.MAX_SENTENCE;
        StringBuilder sequence = new StringBuilder(max);
        for (int i = 0; sequence.length() < max; i++) {
            sequence.append("перефо").append((char) ('а' + i / 32))
                    .append((char) ('а' + i % 32)).append("цховать ");
        }
        run("unknown_window", 12, sequence.substring(0, 350));
        run("unknown_limit", 3, sequence.substring(0, max));
        snapshot("after_unknown_limit");
    }

    private static long percentile(long[] ns, int percent) {
        return ns[(percent * ns.length + 99) / 100 - 1];
    }

    private static void run(String label, int count, String... samples) {
        run(label, count, false, samples);
    }

    private static void run(String label, int count, boolean word, String... samples) {
        long[] cpu = new long[count];
        long[] wall = new long[count];
        long total = 0;
        int withReplacement = 0;
        int accepted = 0;
        for (int i = 0; i < count; i++) {
            if (new SpellReview.Budget().take(samples[i % samples.length])) accepted++;
        }
        for (int i = 0; i < count; i++) {
            String text = samples[i % samples.length];
            long start = THREAD.getCurrentThreadCpuTime();
            long before = System.nanoTime();
            if (label.equals("cold")
                    && !NativeProofreader.openDictionary(System.getenv("ORTHOS_MORPH_CACHE"))) {
                throw new AssertionError("Set ORTHOS_MORPH_CACHE to the full v2 opencorpora.bincache");
            }
            OrthosSpellCheckerService.Reply reply = new OrthosSpellCheckerService.Reply(1, 2,
                    OrthosSpellCheckerService.check(text, FLAGS, 3, word, new SpellReview.Budget()));
            SentenceSuggestionsInfo result = word ? null : reply.sentence();
            SuggestionsInfo single = word ? reply.word() : null;
            wall[i] = System.nanoTime() - before;
            cpu[i] = THREAD.getCurrentThreadCpuTime() - start;
            total += cpu[i];
            boolean candidate = false;
            int slots = word ? 1 : result.getSuggestionsCount();
            for (int n = 0; n < slots; n++) {
                SuggestionsInfo suggestion = word ? single : result.getSuggestionsInfoAt(n);
                if (suggestion.getSuggestionsCount() > 0) {
                    candidate = true;
                    if (text.equals("незнаю") && !"не знаю".equals(suggestion.getSuggestionAt(0))) {
                        throw new AssertionError("wrong correction");
                    }
                }
            }
            if (text.equals("незнаю") && !candidate) throw new AssertionError("no JNI correction");
            if (candidate) withReplacement++;
        }
        Arrays.sort(cpu);
        Arrays.sort(wall);
        System.out.printf(Locale.ROOT,
            "time %s %d %d %d %.6f %.6f %.6f %.6f %.6f%n",
            label, count, accepted, withReplacement, total / (count * 1e6),
            percentile(cpu, 50) / 1e6, percentile(cpu, 95) / 1e6,
            percentile(wall, 50) / 1e6, percentile(wall, 95) / 1e6);
    }

    private static void snapshot(String label) throws Exception {
        System.out.println("memory " + label);
        System.out.flush();
        if (System.in.read() != 'X') throw new AssertionError("missing sampler");
    }

    public static void main(String[] args) throws Exception {
        if (!THREAD.isCurrentThreadCpuTimeSupported()) throw new AssertionError("no CPU clock");
        if (!THREAD.isThreadCpuTimeEnabled()) THREAD.setThreadCpuTimeEnabled(true);
        // Exercise the Java result classes and sampler with a non-Russian request.
        // SpellReview.Budget rejects it before loading the native library.
        new JSONObject("{\"ok\":true}").getBoolean("ok");
        run("control", 10, "no Russian text");
        // The sample strings live in the baseline, not in the measured growth.
        String[] first = null, second = null;
        boolean review = args.length == 1 && "--review".equals(args[0]);
        if (args.length != 0 && !review) {
            String[] samples = java.nio.file.Files.readAllLines(java.nio.file.Path.of(args[0]))
                    .toArray(String[]::new);
            if (samples.length != 2048) throw new AssertionError("incomplete churn fixture");
            first = Arrays.copyOfRange(samples, 0, 1024);
            second = Arrays.copyOfRange(samples, 1024, 2048);
        }
        snapshot("before_load");
        run("cold", 1, "незнаю");
        snapshot("after_cold");
        run("warmup", 100, CHAT);
        snapshot("after_100");
        if (review) {
            reviewMix();
            return;
        }
        if (first != null) {
            run("first_4096_forms", 1024, first);
            snapshot("after_first");
            run("next_4096_forms", 1024, second);
            snapshot("after_second");
            run("first_4096_again", 1024, first);
            snapshot("after_repeat");
            return;
        }
        run("clean", 100, "я не знаю");
        run("typo", 100, "незнаю");
        run("chat", 200, CHAT);
        snapshot("after_500");
        run("extended", 1000, CHAT);
        snapshot("after_1500");
        run("paragraph", 24, PARAGRAPH);
        run("window_350", 12, PARAGRAPH.repeat(4).substring(0, 350));
        snapshot("after_normal");
        int max = SpellReview.MAX_SENTENCE;
        run("normal_limit", 3, PARAGRAPH.repeat(max / PARAGRAPH.length() + 1).substring(0, max));
        snapshot("after_limit");
        // 512 short words should still be checked; twice that density is
        // deliberately rejected by the service before calling the engine.
        run("dense_512", 1, "я ".repeat(512));
        snapshot("after_dense_512");
        run("dense_limit", 1, "я ".repeat(max / 2));
        snapshot("after_dense");
    }
}
