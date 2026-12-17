#!/usr/bin/env bash
# Build the Android app using the SDK directly; no Gradle or Android Studio required.
set -euo pipefail

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
out="$here/build"
main="$here/app/src/main"
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
tools="$sdk/build-tools/35.0.0"
android="$sdk/platforms/android-35/android.jar"
ndk=${ANDROID_NDK_HOME:-"$sdk/ndk/28.2.13676358"}
case "$(uname -s)" in
  Linux) host=linux-x86_64 ;;
  Darwin) host=darwin-x86_64 ;;
  *) echo "Build on Linux or macOS. See $here/BUILD.md." >&2; exit 2 ;;
esac
llvm="$ndk/toolchains/llvm/prebuilt/$host/bin"
target=aarch64-linux-android
abi=arm64-v8a
min=26
apk="orthos-$abi.apk"
if [[ ${1:-} == --help || ${1:-} == -h ]]; then
  echo "Usage: ANDROID_HOME=/path/to/sdk $0"
  echo "Build and verify $out/$apk. See $here/BUILD.md for signing and setup."
  exit 0
fi
if (( $# )); then echo "Unknown argument: $1 (try --help)" >&2; exit 2; fi
if [[ -z "$sdk" ]]; then echo "Set ANDROID_HOME. See $here/BUILD.md." >&2; exit 2; fi
for tool in java keytool python3 cargo zip; do
  command -v "$tool" >/dev/null || { echo "Missing $tool. See $here/BUILD.md." >&2; exit 2; }
done
for file in "$android" "$tools"/{aapt2,d8,dexdump,zipalign,apksigner,core-lambda-stubs.jar} "$llvm/$target$min-clang" "$llvm/llvm-readelf"; do
  [[ -f "$file" ]] || { echo "Missing $file. Check ANDROID_HOME and $here/BUILD.md." >&2; exit 2; }
done

mkdir -p "$out"
tmp=$(mktemp -d "$out/.apk.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp"/{java,classes,dex} "$tmp/lib/$abi" "$tmp/assets"
cp "$here/../../LICENSE" "$tmp/assets/LICENSE"
cp "$here/OpenCorpora.txt" "$tmp/assets/OpenCorpora.txt"

# The UI and service use only the platform APIs. Always compile from a clean staging directory.
echo "==> Android resources and Java"
res=$(python3 "$here/dictionary-link-resource.py" "$main/res" "$tmp/configured-res")
"$tools/aapt2" compile --dir "$res" -o "$tmp/res.zip"
"$tools/aapt2" link -o "$tmp/base.apk" --manifest "$main/AndroidManifest.xml" \
  --min-sdk-version "$min" --target-sdk-version 35 --version-code "${ORTHOS_VERSION_CODE:-12}" \
  --version-name "${ORTHOS_VERSION_NAME:-0.10.0}" -I "$android" -A "$tmp/assets" --java "$tmp/java" "$tmp/res.zip"
sources=()
while IFS= read -r -d '' src; do sources+=("$src"); done < <(find "$main/java" "$tmp/java" -name '*.java' -print0)
java -m jdk.compiler/com.sun.tools.javac.Main -encoding UTF-8 -source 8 -target 8 -Xlint:-options \
  -bootclasspath "$tools/core-lambda-stubs.jar:$android" -d "$tmp/classes" "${sources[@]}"
classes=()
while IFS= read -r -d '' cls; do classes+=("$cls"); done < <(find "$tmp/classes" -name '*.class' -print0)
"$tools/d8" --release --lib "$android" --min-api "$min" --output "$tmp/dex" "${classes[@]}"

echo "==> Orthos JNI ($abi)"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$llvm/$target$min-clang"
export CC_aarch64_linux_android="$llvm/$target$min-clang"
export CXX_aarch64_linux_android="$llvm/$target$min-clang++"
export AR_aarch64_linux_android="$llvm/llvm-ar"
cargo_out=${CARGO_TARGET_DIR:-"$out/cargo"}
cargo build --release --locked --target "$target" --target-dir "$cargo_out" \
  --manifest-path "$here/native/Cargo.toml"
cp "$cargo_out/$target/release/liborthos_android.so" "$tmp/lib/$abi/"
# Directly mmap the uncompressed library from the APK (including on 16 KiB devices).
(
  cd "$tmp"
  mv dex/classes.dex .
  touch -t 200001010000 classes.dex "lib/$abi/liborthos_android.so"
  zip -qX0 base.apk classes.dex "lib/$abi/liborthos_android.so"
)
"$tools/zipalign" -P 16 4 "$tmp/base.apk" "$tmp/aligned.apk"

echo "==> Signing"
if [[ -n ${ORTHOS_KEYSTORE:-} ]]; then
  ks=$ORTHOS_KEYSTORE
  alias_name=${ORTHOS_KEY_ALIAS:-orthos}
  pass=${ORTHOS_KEYSTORE_PASS_FILE:?Set ORTHOS_KEYSTORE_PASS_FILE for your signing key}
else
  # Local builds share an installation identity without putting the private key in git.
  keys="${XDG_DATA_HOME:-$HOME/.local/share}/orthos/android"
  ks="$keys/local.p12"
  alias_name=orthos
  pass="$keys/local.pass"
  if [[ ! -e "$ks" && ! -e "$pass" ]]; then
    (
      umask 077
      mkdir -p "$keys"
      set -C  # refuse to overwrite another build’s passphrase
      python3 -c 'import secrets; print(secrets.token_urlsafe(32))' > "$pass"
      keytool -genkeypair -keystore "$ks" -storetype PKCS12 -alias "$alias_name" \
        -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Orthos Local Build" \
        -storepass:file "$pass" -keypass:file "$pass"
    )
  fi
  [[ -s "$ks" && -s "$pass" ]] || { echo "Incomplete local signing key in $keys." >&2; exit 1; }
  echo "Local signing key: $ks (keep private; reuse for updates)"
fi
"$tools/apksigner" sign --ks "$ks" --ks-key-alias "$alias_name" --ks-pass "file:$pass" \
  --v4-signing-enabled false --debuggable-apk-permitted false --out "$tmp/$apk" "$tmp/aligned.apk"
checks=()
if [[ -z ${ORTHOS_ANDROID_DICTIONARY_URL:-} ]]; then checks+=(--public); fi
python3 "$here/verify-apk.py" "${checks[@]}" "$tmp/$apk"
mv -f "$tmp/$apk" "$out/$apk"
echo "APK: $out/$apk"
