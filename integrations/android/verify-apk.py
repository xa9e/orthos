#!/usr/bin/env python3
"""Inspect the *signed* Android artifact, without an emulator or a connected phone."""
import argparse
import hashlib
import os
import platform
import re
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path


def run(*args):
    return subprocess.check_output(args, text=True)


def require(condition, message):
    if not condition:
        raise SystemExit(f"APK verification failed: {message}")


def require_public_links(resources):
    # Check the signed APK, not the checkout or the environment used to build it.
    # An extra locale-specific URL would otherwise bypass the public default.
    sections = re.split(r"(?m)^[ \t]*resource 0x[\da-fA-F]+ ", resources)
    for name, value in (
        ("dictionary_download_url", ""),
        ("dictionary_release_url", "https://github.com/xa9e/orthos/releases/tag/morph-cache-v2"),
    ):
        title = f"string/{name}"
        entries = [part.splitlines() for part in sections if part.startswith(title + "\n")]
        # Never echo the observed value; a mistaken override can contain a private URL.
        require(len(entries) == 1 and [line.strip() for line in entries[0][1:] if line.strip()]
                == [f'() "{value}"'], f"unexpected public resource {title}")


def main(apk, public=False):
    sdk = Path(os.getenv("ANDROID_HOME") or os.environ["ANDROID_SDK_ROOT"])
    tools = sdk / "build-tools/35.0.0"
    ndk = Path(os.getenv("ANDROID_NDK_HOME") or sdk / "ndk/28.2.13676358")
    host = f"{platform.system().lower()}-x86_64"
    readelf = ndk / "toolchains/llvm/prebuilt" / host / "bin/llvm-readelf"

    signatures = run(tools / "apksigner", "verify", "--verbose", "--print-certs", apk)
    for line in signatures.splitlines():
        if line.startswith(("Verified using v2 ", "Verified using v3 ", "Signer #1 certificate SHA-256")):
            print(line)
    if public:
        for scheme in ("v2", "v3"):
            require(any(line.startswith(f"Verified using {scheme} ") and line.endswith(": true")
                        for line in signatures.splitlines()), f"missing {scheme} signature")
        require_public_links(run(tools / "aapt2", "dump", "resources", apk))
        print("Public dictionary link: GitHub Releases morph-cache-v2 · no download override")
    run(tools / "zipalign", "-c", "-P", "16", "4", apk)
    badging = run(tools / "aapt2", "dump", "badging", apk)
    for expected in ("package: name='org.orthos.proofreader'", "minSdkVersion:'26'",
                     "targetSdkVersion:'35'", "native-code: 'arm64-v8a'"):
        require(expected in badging, expected)
    manifest = run(tools / "aapt2", "dump", "xmltree", "--file", "AndroidManifest.xml", apk)
    require("E: uses-permission" not in manifest, "unexpected runtime or install permission")
    # Android also binds privileged services by declaration, not uses-permission.
    # Inferring adjacent letters from text must not add an IME or accessibility service.
    require(manifest.count("E: service ") == 1, "expected only the spell-check service")
    for forbidden in ("android.permission.BIND_INPUT_METHOD", "android.view.InputMethod",
                      "android.permission.BIND_ACCESSIBILITY_SERVICE",
                      "android.accessibilityservice.AccessibilityService"):
        require(forbidden not in manifest, f"unexpected service: {forbidden}")
    for expected in (".OrthosApplication", ".MainActivity", ".OrthosSpellCheckerService", "android.intent.category.LAUNCHER", "android.intent.action.PROCESS_TEXT",
                     "android.intent.action.SEND", "android.service.textservice.SpellCheckerService",
                     "android.view.textservice.scs", "android.permission.BIND_TEXT_SERVICE"):
        require(expected in manifest, f"missing {expected}")
    subtype = run(tools / "aapt2", "dump", "xmltree", "--file", "res/xml/orthos_spell_checker.xml", apk)
    require("ru_RU" in subtype and "ru-RU" in subtype, "missing Russian spell-check subtype")
    print("min API 26, target 35 · launcher, selection, share, ru-RU spell checker · no requested permissions")

    with zipfile.ZipFile(apk) as archive, tempfile.TemporaryDirectory() as stage:
        lib = "lib/arm64-v8a/liborthos_android.so"
        require(archive.getinfo(lib).compress_type == zipfile.ZIP_STORED, "compressed native library")
        demo = (Path(__file__).resolve().parents[2] / "data/lexicon/demo_morph.tsv").read_bytes()
        require(demo[:1024] not in archive.read(lib), "embedded demo morphology")
        dex = run(tools / "dexdump", archive.extract("classes.dex", stage))
        require(archive.read("assets/OpenCorpora.txt") == Path(__file__).with_name("OpenCorpora.txt").read_bytes(),
                "missing or incorrect OpenCorpora notice")
        for cls in ("OrthosApplication", "MorphPack", "MainActivity", "OrthosSpellCheckerService", "NativeProofreader"):
            require(re.search(rf"Class descriptor\s*:\s*'Lorg/orthos/proofreader/{cls};'", dex),
                    f"missing {cls} in DEX")
        elf = run(readelf, "-hldW", "--dyn-syms", archive.extract(lib, stage))
    require(re.search(r"Machine:\s+AArch64", elf), "not ARM64")
    loads = [int(line.split()[-1], 16) for line in elf.splitlines() if line.strip().startswith("LOAD ")]
    require(loads and min(loads) >= 16384, "native LOAD segment below 16 KiB alignment")
    for name in ("prepareDictionary", "openDictionary"):
        method = (rf"NativeProofreader;\)\s+name\s+: '{name}'\s+"
                  rf"type\s+: '\(Ljava/lang/String;\)Z'\s+access\s+: [^\n]*STATIC NATIVE")
        require(re.search(method, dex), f"incorrect Java declaration for {name}")
        require(re.search(rf"Java_org_orthos_proofreader_NativeProofreader_{name}$", elf, re.M),
                f"missing JNI entry {name}")
    for name in ("check", "fix", "checkFragment", "fixFragment"):
        extra = "" if name.endswith("Fragment") else "Z"
        method = (rf"NativeProofreader;\)\s+name\s+: '{name}'\s+"
                  rf"type\s+: '\(Ljava/lang/String;{extra}\)Ljava/lang/String;'\s+access\s+: [^\n]*STATIC NATIVE")
        require(re.search(method, dex), f"incorrect Java declaration for {name}")
        require(re.search(rf"Java_org_orthos_proofreader_NativeProofreader_{name}$", elf, re.M),
                f"missing JNI entry {name}")
    deps = set(re.findall(r"\(NEEDED\).*?\[([^]]+)\]", elf))
    require(deps <= {"libc.so", "libm.so", "libdl.so", "liblog.so", "libandroid.so"},
            f"unexpected shared library: {sorted(deps)}")
    print(f"ARM64 · OpenCorpora import · JNI check/fix/checkFragment/fixFragment · 16 KiB ZIP + ELF · {', '.join(sorted(deps))}")
    print(f"SHA-256: {hashlib.sha256(apk.read_bytes()).hexdigest()}  {apk.name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--public", action="store_true",
                        help="require GitHub Releases without a direct download override, and v2 + v3 signatures")
    parser.add_argument("apk", type=Path)
    args = parser.parse_args()
    try:
        main(args.apk.resolve(), args.public)
    except (OSError, KeyError, zipfile.BadZipFile, subprocess.CalledProcessError) as exc:
        sys.exit(f"APK verification failed: {exc}")
