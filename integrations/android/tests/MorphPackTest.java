package org.orthos.proofreader;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** Full offline import with the real JNI and a scratch private directory. */
public final class MorphPackTest {
    private static void expect(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    private static byte[] archive(String entry) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ZipOutputStream zip = new ZipOutputStream(bytes)) {
            zip.putNextEntry(new ZipEntry(entry));
            zip.write("RLM2".getBytes("UTF-8"));
        }
        return bytes.toByteArray();
    }

    private static void reject(File root, byte[] invalid) throws IOException {
        try {
            MorphPack.install(root, new ByteArrayInputStream(invalid), n -> {});
            throw new AssertionError("Accepted an invalid or duplicate pack");
        } catch (IOException expected) {
            expect(!new File(root, "opencorpora-v2.partial").exists());
        }
    }

    public static void main(String[] args) throws Exception {
        File root = new File(args[0]);
        Path cache = MorphPack.cache(root).toPath();
        expect(!NativeProofreader.openDictionary(cache.toString()));
        expect(NativeProofreader.checkFragment("незнаю").contains("\"ok\":false"));
        reject(root, new byte[] {1, 2, 3});
        reject(root, archive("../escape"));
        reject(root, archive("opencorpora.bincache"));
        expect(!Files.exists(cache.getParent()) && !new File(root, "escape").exists());
        File old = new File(root, "opencorpora-v2.partial");
        expect(old.mkdir());
        expect(new File(old, "opencorpora.bincache").createNewFile());
        expect(MorphPack.hasSpace(root));
        expect(!old.exists());
        int[] percent = {0};
        try (FileInputStream in = new FileInputStream(args[1])) {
            MorphPack.install(root, in, n -> {
                expect(n == percent[0] + 1);
                percent[0] = n;
            });
        }
        expect(percent[0] == 99 && Files.size(cache) == 896119138);
        reject(root, new byte[0]); // No overwrite, even before the engine has opened it.
        expect(!NativeProofreader.prepareDictionary(cache.toString()));
        expect(NativeProofreader.openDictionary(cache.toString()));
        expect(NativeProofreader.openDictionary(cache.toString()));
        expect(NativeProofreader.checkFragment("незнаю").contains("\"replacement\":\"не знаю\""));
        expect(NativeProofreader.fixFragment("Девочка пришёл").contains("Девочка пришла"));
        System.out.println("MorphPack: checked full import, indexes, retry and no overwrite");
    }
}
