#!/usr/bin/env python3
"""Optional full editor tests. The Android build never runs or depends on this helper."""
import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
APP = HERE.parents[1]
MAIN = APP / "app/src/main"
CACHE = APP / "build/robolectric"
JAVAC = ["java", "-m", "jdk.compiler/com.sun.tools.javac.Main", "-encoding", "UTF-8", "-proc:none"]


def artifact(line, download):
    sha, coord = line.split()
    group, name, version, ext = coord.split(":")
    file = CACHE / f"{name}-{version}.{ext}"
    if not file.exists():
        if not download:
            raise SystemExit(f"Missing {file.name}; pass --download to fetch the test dependencies.")
        host = ("https://dl.google.com/dl/android/maven2" if group.startswith("androidx.")
                else "https://repo.maven.apache.org/maven2")
        url = f"{host}/{group.replace('.', '/')}/{name}/{version}/{file.name}"
        with tempfile.TemporaryDirectory(dir=CACHE) as directory:
            tmp = Path(directory) / "download"
            with urllib.request.urlopen(url, timeout=120) as source, tmp.open("wb") as dest:
                shutil.copyfileobj(source, dest)
            tmp.replace(file)
    with file.open("rb") as source:
        digest = hashlib.sha256()
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != sha:
        raise SystemExit(f"SHA-256 mismatch: {file}. Remove this file before retrying.")
    return file


def test(stage, args):
    sdk = Path(os.environ["ANDROID_HOME"])
    cache = Path(os.environ.get("ORTHOS_MORPH_CACHE", "")).resolve()
    if not cache.is_file() or cache.name != "opencorpora.bincache":
        raise SystemExit("Set ORTHOS_MORPH_CACHE to the full v2 opencorpora.bincache.")
    storage = stage / "storage"
    storage.mkdir()
    (storage / "opencorpora-v2").symlink_to(cache.parent, target_is_directory=True)
    tools = sdk / "build-tools/35.0.0"
    android = sdk / "platforms/android-35/android.jar"
    CACHE.mkdir(parents=True, exist_ok=True)
    lock = (HERE / "dependencies.lock").read_text().splitlines()
    jars = []
    with ThreadPoolExecutor(max_workers=5) as pool:
        for file in pool.map(lambda line: artifact(line, args.download), lock):
            if file.name.startswith("android-all-instrumented-"):
                continue  # resolved separately by Robolectric in offline mode
            if file.suffix == ".aar":
                with zipfile.ZipFile(file) as archive:
                    jar = stage / file.with_suffix(".jar").name
                    jar.write_bytes(archive.read("classes.jar"))
                    file = jar
            jars.append(file)

    # Use a library built for the host JVM, never the cross-compiled ARM64 shared object.
    run = subprocess.check_call
    host = APP / "build/host"
    run(["cargo", "build", "--locked", "--release", "--manifest-path", APP / "native/Cargo.toml",
         "--target-dir", host])
    classes = stage / "classes"
    config = classes / "com/android/tools/test_config.properties"
    config.parent.mkdir(parents=True)
    manifest = MAIN / "AndroidManifest.xml"
    resources = stage / "resources.ap_"
    res = subprocess.check_output([sys.executable, APP / "dictionary-link-resource.py",
                                   MAIN / "res", stage / "configured-res"], text=True).strip()
    run([tools / "aapt2", "compile", "--dir", res, "-o", stage / "res.zip"])
    run([tools / "aapt2", "link", "-o", resources, "--manifest", manifest,
         "--min-sdk-version", "26", "--target-sdk-version", "35", "-I", android,
         "--java", stage / "java", stage / "res.zip"])
    config.write_text(f"android_merged_manifest={manifest}\nandroid_resource_apk={resources}\n"
                      f"android_merged_resources={res}\nandroid_custom_package=org.orthos.proofreader\n")
    run([*JAVAC, "-source", "8", "-target", "8", "-Xlint:-options", "-bootclasspath",
         f"{tools / 'core-lambda-stubs.jar'}:{android}", "-d", classes,
         *(MAIN / "java").rglob("*.java"), *(stage / "java").rglob("*.java")])
    cp = os.pathsep.join(map(str, (classes, *jars, android)))
    run([*JAVAC, "-classpath", cp, "-d", classes, HERE / "Integration.java",
         HERE / "DictionaryImport.java"])
    for api in args.api:
        # Isolate class loaders: one JNI library can only be loaded once in a process.
        print(f"Robolectric API {api}", flush=True)
        java = ["java", f"-Dorthos.test.storage={storage}", "-Xmx1g", "-Djava.awt.headless=true", f"-Djava.io.tmpdir={stage}",
             f"-Djava.library.path={host / 'release'}", f"-Drobolectric.enabledSdks={api}",
             "-Drobolectric.offline=true", f"-Drobolectric.dependency.dir={CACHE}",
             "-cp", cp, "org.junit.runner.JUnitCore"]
        run([*java, "org.orthos.proofreader.Integration"])
        if args.pack:
            run([java[0], f"-Dorthos.test.pack={args.pack.resolve()}", *java[1:],
                 "org.orthos.proofreader.DictionaryImport"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, help="test a real import too (needs 1.1 GB scratch)")
    parser.add_argument("--download", action="store_true", help="fetch missing test artifacts (~700 MiB)")
    parser.add_argument("--api", type=int, choices=(26, 35, 36), nargs="+", default=[35])
    with tempfile.TemporaryDirectory() as staging:
        test(Path(staging), parser.parse_args())
