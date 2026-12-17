#!/usr/bin/env python3
"""Compare process memory at JNI checkpoints and call CPU/wall time. No phone or network."""
import argparse
import json
from pathlib import Path
import platform
import re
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


def run(cmd):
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
            if proc.wait() != 0 or "after_dense" not in snapshots:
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
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    bench = Path(__file__).resolve().parent
    src = bench.parents[1] / "app/src/main/java/org/orthos/proofreader"
    classes = ["SpellReview", "NativeProofreader", "OrthosSpellCheckerService"]
    with tempfile.TemporaryDirectory() as stage:
        subprocess.run(["java", "-m", "jdk.compiler/com.sun.tools.javac.Main",
                        "-proc:none", "-encoding", "UTF-8", "-d", stage, "-cp", args.android_all,
                        *(src / f"{name}.java" for name in classes), bench / "ServiceBench.java"],
                       check=True)
        cmd = ["java", "-Xms16m", "-Xmx64m", "-Xss1m", "-XX:+UseSerialGC",
               "-XX:TieredStopAtLevel=1", f"-Djava.library.path={args.jni.resolve()}",
               "-cp", f"{stage}:{args.android_all}", "org.orthos.proofreader.ServiceBench"]
        print(json.dumps({"arch": platform.machine(), "runs": [run(cmd) for _ in range(args.runs)]},
                         indent=2))


if __name__ == "__main__":
    main()
