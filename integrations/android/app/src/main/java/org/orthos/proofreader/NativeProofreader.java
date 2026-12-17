package org.orthos.proofreader;

/** Thin JNI entry points. First use loads the local engine; call off the UI thread. */
final class NativeProofreader {
    static {
        System.loadLibrary("orthos_android");
    }

    private NativeProofreader() {}

    // prepareDictionary is only for the unpublished stage after checking its digests.
    static native boolean prepareDictionary(String cachePath);
    static native boolean openDictionary(String cachePath);

    static native String check(String text, boolean strict);
    static native String fix(String text, boolean strict);

    // The system service and editor share the same conversation profile.
    static native String checkFragment(String text);
    static native String fixFragment(String text);
}
