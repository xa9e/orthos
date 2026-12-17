package org.orthos.proofreader;

import java.io.BufferedInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.FilterInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.math.BigInteger;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;
import java.util.function.IntConsumer;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/** One pinned, full release. No archive entry ever supplies a filesystem path. */
final class MorphPack {
    private MorphPack() {}

    private static final String DIRECTORY = "opencorpora-v2";
    private static final String CACHE = "opencorpora.bincache";
    private static final String[] NAMES = {CACHE, CACHE + ".idx", CACHE + ".lidx", "OpenCorpora.txt"};
    private static final int[] BYTES = {896119138, 130683053, 31958975, 372};
    private static final String[] SHA256 = {
            "9e51e56ab3b8dd9bef5119a744aafaf57b3facab09dd27107863fb372563cf36",
            "b2e73a2feb962c024d0e29ef39511aca723d238d0dbc0a1c9455dadd769f094b",
            "6566fe2e73eb01204f99b8f664876a3f6aab99752e41b3a039b47f1bd318a1ef",
            "a8f4fc4104d31fdd91c0644ae20d0083ae51ac64a64ea1e86e91e9968fb04588"
    };
    private static final long TOTAL = 1_058_761_538L;
    private static final long RESERVE = 32L * 1024 * 1024;

    static File cache(File root) {
        return new File(new File(root, DIRECTORY), CACHE);
    }

    // Reclaim only our unpublished staging files after process death. Never
    // remove a published dictionary, an unrelated file or a provider's copy.
    static boolean hasSpace(File root) throws IOException {
        clearStage(new File(root, DIRECTORY + ".partial"));
        return root.getUsableSpace() >= TOTAL + RESERVE;
    }

    private static void clearStage(File stage) throws IOException {
        if (!Files.exists(stage.toPath(), LinkOption.NOFOLLOW_LINKS)) return;
        if (!Files.isDirectory(stage.toPath(), LinkOption.NOFOLLOW_LINKS)) {
            throw new IOException("Invalid staging directory");
        }
        for (String name : NAMES) Files.deleteIfExists(new File(stage, name).toPath());
        Files.delete(stage.toPath()); // Do not recurse into unexpected content.
    }

    private static InputStream bounded(InputStream source) {
        return new FilterInputStream(source) {
            private int remaining = 192 * 1024 * 1024;

            @Override public int read() throws IOException {
                if (remaining == 0) throw new IOException("Oversized ZIP");
                int next = super.read();
                if (next != -1) remaining--;
                return next;
            }

            @Override public int read(byte[] bytes, int offset, int length) throws IOException {
                if (remaining == 0) throw new IOException("Oversized ZIP");
                int count = super.read(bytes, offset, Math.min(length, remaining));
                if (count > 0) remaining -= count;
                return count;
            }
        };
    }

    // All calls run serially on the app's single importer thread. The target
    // lives in private no-backup storage, on the same volume as the stage.
    static void install(File root, InputStream input, IntConsumer progress) throws IOException {
        File target = new File(root, DIRECTORY);
        if (Files.exists(target.toPath(), LinkOption.NOFOLLOW_LINKS)) {
            throw new IOException("Dictionary already installed");
        }
        File stage = new File(root, DIRECTORY + ".partial");
        Files.createDirectory(stage.toPath());
        try {
            extract(stage, input, progress);
            File cache = new File(stage, CACHE);
            if (!NativeProofreader.prepareDictionary(cache.getAbsolutePath())) {
                throw new IOException("Invalid dictionary or index timestamp");
            }
            // Same-parent directory rename publishes all files together.
            if (target.exists() || !stage.renameTo(target)) throw new IOException("Cannot publish");
        } finally {
            clearStage(stage);
        }
    }

    private static void extract(File stage, InputStream input, IntConsumer progress) throws IOException {
        MessageDigest sha;
        try {
            sha = MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException impossible) {
            throw new AssertionError(impossible);
        }
        byte[] buffer = new byte[64 * 1024];
        long total = 0;
        int percent = 0;
        try (ZipInputStream zip = new ZipInputStream(new BufferedInputStream(bounded(input), buffer.length))) {
            for (int i = 0; i < NAMES.length; i++) {
                ZipEntry entry = zip.getNextEntry();
                if (entry == null || !NAMES[i].equals(entry.getName())
                        || (entry.getSize() >= 0 && entry.getSize() != BYTES[i])) {
                    throw new IOException("Wrong release or entry");
                }
                int left = BYTES[i];
                try (FileOutputStream output = new FileOutputStream(new File(stage, NAMES[i]))) {
                    for (int size; (size = zip.read(buffer)) != -1;) {
                        if (size > left) throw new IOException("Oversized asset");
                        left -= size;
                        output.write(buffer, 0, size);
                        sha.update(buffer, 0, size);
                        total += size;
                        int current = (int) (total * 100 / TOTAL);
                        if (current > percent && current < 100) progress.accept(percent = current);
                    }
                    String digest = String.format(Locale.ROOT, "%064x", new BigInteger(1, sha.digest()));
                    if (left != 0 || !SHA256[i].equals(digest)) throw new IOException("Invalid asset");
                    output.getFD().sync();
                }
            }
            if (zip.getNextEntry() != null) throw new IOException("Unexpected asset");
        }
    }
}
