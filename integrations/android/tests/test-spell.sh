#!/usr/bin/env bash
# Host tests for the Android spell checker. No network or device access.
set -euo pipefail

tests=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
src="$tests/../app/src/main/java/org/orthos/proofreader"
platform="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}/platforms/android-35/android.jar"
if [[ ! -f "$platform" ]]; then
  echo "Set ANDROID_HOME to an SDK with platforms;android-35 (see BUILD.md)." >&2
  exit 2
fi
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -source 8 -target 8 \
  -Xlint:all,-options -bootclasspath "$platform" -d "$tmp" \
  "$src"/{SpellReview,NativeProofreader,OrthosSpellCheckerService,Review,ServiceSample}.java \
  "$tests"/{SpellReviewTest,SpellRepliesTest,EditorReviewTest}.java
java -cp "$tmp" org.orthos.proofreader.SpellReviewTest

# Optional: set BOTH variables to use actual Android framework data objects
# (Maven org.robolectric:android-all:15-robolectric-12650502) and a host JNI
# build (cargo build --locked --manifest-path integrations/android/native/Cargo.toml;
# ORTHOS_JNI_DIR=integrations/android/native/target/debug, or your target directory).
if [[ -n "${ANDROID_ALL_JAR:-}" || -n "${ORTHOS_JNI_DIR:-}" ]]; then
  : "${ANDROID_ALL_JAR:?Set ANDROID_ALL_JAR to an android-all jar, not the SDK stubs}"
  : "${ORTHOS_JNI_DIR:?Set ORTHOS_JNI_DIR to the directory containing host liborthos_android}"
  : "${ORTHOS_MORPH_CACHE:?Set ORTHOS_MORPH_CACHE to a production opencorpora.bincache file}"
  for test in SpellRepliesTest EditorReviewTest; do
    java -Xcheck:jni -Xss1m -Djava.library.path="$ORTHOS_JNI_DIR" \
      -cp "$tmp:$ANDROID_ALL_JAR" "org.orthos.proofreader.$test"
  done
else
  echo "Optional host JNI replies skipped. See $tests/test-spell.sh."
fi

# Optional end-to-end import into a fresh private directory (1.1 GB free).
if [[ -n "${ORTHOS_ANDROID_PACK:-}" ]]; then
  : "${ORTHOS_JNI_DIR:?Set ORTHOS_JNI_DIR to the directory containing host liborthos_android}"
  java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -d "$tmp" \
    "$src"/{NativeProofreader,MorphPack}.java "$tests/MorphPackTest.java"
  java -Xcheck:jni -Xmx32m -Xss1m -Djava.library.path="$ORTHOS_JNI_DIR" \
    -cp "$tmp" org.orthos.proofreader.MorphPackTest "$tmp" "$ORTHOS_ANDROID_PACK"
fi
