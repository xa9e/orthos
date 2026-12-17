package org.orthos.proofreader;

/** Thin JNI entry points. First use loads the local engine; call off the UI thread. */
final class NativeProofreader {
    static {
        System.loadLibrary("orthos_android");
    }

    private NativeProofreader() {}

    static native String check(String text, boolean strict);
    static native String checkFragment(String text);
    static native String fix(String text, boolean strict);
}
