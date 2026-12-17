#!/usr/bin/env python3
"""Compare process memory at JNI checkpoints and call CPU/wall time. No phone or network."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import struct
import subprocess
import tempfile


def memory(pid):
    # Use kernel rollups: summing per-VMA PSS rounds away many small fractions.
    maps = (Path("/proc") / str(pid) / "smaps_rollup").read_text()
    counts = {name: int(kib) for name, kib in
              re.findall(r"^(Rss|Pss|Anonymous|Private_Dirty):\s+(\d+)", maps, re.M)}
    counts["lib_rss"] = 0
    ortho = False
    for line in (Path("/proc") / str(pid) / "smaps").read_text().splitlines():
        if re.match(r"^[0-9a-f]+-[0-9a-f]+ ", line):
            ortho = line.endswith("/liborthos_android.so")
        elif line.startswith("Rss:") and ortho:
            counts["lib_rss"] += int(line.split()[1])
    status = (Path("/proc") / str(pid) / "status").read_text()
    counts["VmHWM"] = int(re.search(r"^VmHWM:\s+(\d+)", status, re.M)[1])
    return counts


def churn_samples(cache, destination):
    """8,192 distinct Russian forms in deterministic RLI3 bucket order."""
    forms = {}
    with Path(str(cache) + ".idx").open("rb") as source:
        if source.read(4) != b"RLI3":
            raise ValueError("expected official morph-cache-v2 RLI3")
        # Header + directory. Each record: hash, RLM2 offset, UTF-8 length and key.
        source.seek(40 + 65536 * 12)
        while len(forms) < 8192:
            _, _, size = struct.unpack("<QQI", source.read(20))
            if not 0 < size <= 4096:
                raise ValueError("invalid indexed form length")
            word = source.read(size).decode("utf-8")
            if re.fullmatch("[а-яё]{4,15}", word):
                forms[word] = None
    words = list(forms)
    destination.write_text("\n".join(" ".join(words[i:i + 4]) for i in range(0, 8192, 4)),
                           encoding="utf-8")


def run(cmd, final_snapshot):
    times, snapshots = {}, {}
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        try:
            for line in proc.stdout:
                what, name, *params = line.split()
                if what == "memory":
                    snapshots[name] = memory(proc.pid)
                    proc.stdin.write("X")
                    proc.stdin.flush()
                elif what == "time":
                    fields = ["cpu_mean", "cpu_p50", "cpu_p95", "wall_p50", "wall_p95"]
                    times[name] = dict(zip(fields, map(float, params[3:]), strict=True),
                                       n=int(params[0]), accepted=int(params[1]), candidates=int(params[2]))
                else:
                    raise ValueError(line)
            if proc.wait() != 0 or final_snapshot not in snapshots:
                raise RuntimeError("incomplete benchmark")
            if snapshots["before_load"]["lib_rss"] or not snapshots["after_cold"]["lib_rss"]:
                raise RuntimeError("JNI library load not observed at the expected checkpoint")
        finally:
            if proc.poll() is None:
                proc.kill()
    return {"time_ms": times, "process_kib": snapshots}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jni", type=Path, required=True, help="directory with release host .so")
    parser.add_argument("--android-all", type=Path, required=True, help="Android API implementation jar")
    parser.add_argument("--runs", type=int, default=3)
    mix = parser.add_mutually_exclusive_group()
    mix.add_argument("--churn", action="store_true",
                     help="exercise eviction on 8192 unique dictionary forms instead of the chat mix")
    mix.add_argument("--review", action="store_true",
                     help="measure spelling edits, particles, incomplete words and unknown-token bursts")
    args = parser.parse_args()
    cache = Path(os.environ.get("ORTHOS_MORPH_CACHE", ""))
    if not cache.is_file():
        parser.error("Set ORTHOS_MORPH_CACHE to the full v2 opencorpora.bincache")
    if args.runs < 1:
        parser.error("--runs must be positive")
    bench = Path(__file__).resolve().parent
    src = bench.parents[1] / "app/src/main/java/org/orthos/proofreader"
    classes = ["SpellReview", "Review", "NativeProofreader", "OrthosSpellCheckerService"]
    with tempfile.TemporaryDirectory() as stage:
        subprocess.run(["java", "-m", "jdk.compiler/com.sun.tools.javac.Main",
                        "-proc:none", "-encoding", "UTF-8", "-d", stage, "-cp", args.android_all,
                        *(src / f"{name}.java" for name in classes), bench / "ServiceBench.java"],
                       check=True)
        cmd = ["java", "-Xms16m", "-Xmx64m", "-Xss1m", "-XX:+UseSerialGC",
               "-XX:TieredStopAtLevel=1", f"-Djava.library.path={args.jni.resolve()}",
               "-cp", f"{stage}:{args.android_all}", "org.orthos.proofreader.ServiceBench"]
        if args.churn:
            samples = Path(stage) / "samples.txt"
            churn_samples(cache, samples)
            cmd.append(samples)
            final = "after_repeat"
        elif args.review:
            cmd.append("--review")
            final = "after_unknown_limit"
        else:
            final = "after_dense"
        print(json.dumps({"arch": platform.machine(), "runs": [run(cmd, final) for _ in range(args.runs)]},
                         indent=2))


if __name__ == "__main__":
    main()
