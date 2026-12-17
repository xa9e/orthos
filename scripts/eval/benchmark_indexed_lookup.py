#!/usr/bin/env python3
"""Linux microbenchmark for open-vocabulary checks on a real OpenCorpora release.

    python3 scripts/eval/benchmark_indexed_lookup.py target/release/orthos \
        /path/to/opencorpora.bincache [--baseline /path/to/old/orthos]

Samples the first N distinct-letter Cyrillic forms (6..12 letters) in RLI3
bucket order. Checks clean controls, then independently doubles the middle
letter in each. A generated *known* word is a negative control, not a typo.
Each pass starts a fresh checker. This is a deterministic storage/regression
probe, not an estimate of proofreading precision on natural text or on Android.
--oov-stream also replays the same fresh, unknown one-edit tokens one at a
time and in bursts of 32. Only aggregate counts and timings are emitted,
never dictionary rows.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import statistics
import struct
import subprocess
import sys
import time
from pathlib import Path
from typing import BinaryIO

HEADER = struct.Struct("<4sQQIIIQ")
BUCKET = struct.Struct("<QI")
RECORD = struct.Struct("<QQI")
CYRILLIC = re.compile("[а-яё]{6,12}")


def read_record(index: BinaryIO) -> bytes:
    _, _, size = RECORD.unpack(index.read(RECORD.size))
    if size > 1_048_576:
        raise ValueError("bad RLI3 field length")
    return index.read(size)


def contains(index: BinaryIO, key: bytes, buckets: int) -> bool:
    # Independent exact membership oracle. Never use the checker under test to
    # decide which injected examples it ought to flag.
    value = 0xCBF29CE484222325
    for byte in key:
        value = ((value ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    index.seek(HEADER.size + BUCKET.size * (value & (buckets - 1)))
    offset, count = BUCKET.unpack(index.read(BUCKET.size))
    index.seek(offset)
    return any(read_record(index) == key for _ in range(count))


def full_index(index: BinaryIO, cache: Path) -> tuple[int, int]:
    tag, length, secs, nanos, buckets, entries, _ = HEADER.unpack(index.read(HEADER.size))
    stat = cache.stat()
    if (tag != b"RLI3" or entries < 3_000_000 or buckets != 65_536
            or length != stat.st_size or secs * 1_000_000_000 + nanos != stat.st_mtime_ns):
        raise ValueError("expected the current production RLI3 index; run orthos morph-install")
    return buckets, entries


def sample(cache: Path, size: int) -> tuple[list[str], list[str], list[bool]]:
    with Path(f"{cache}.idx").open("rb") as index:
        buckets, entries = full_index(index, cache)
        index.seek(HEADER.size + BUCKET.size * buckets)
        words = []
        for _ in range(entries):
            word = read_record(index).decode("utf-8")
            if CYRILLIC.fullmatch(word) and len(set(word)) == len(word):
                words.append(word)
                if len(words) == size:
                    break
        if len(words) != size:
            raise ValueError("requested more distinct-letter words than the index contains")
        generated = []
        for word in words:
            pos = len(word) // 2
            generated.append(word[:pos] + word[pos] + word[pos:])
        known = [contains(index, item.encode("utf-8"), buckets) for item in generated]
    return words, generated, known


def mutate(word: str, i: int) -> str:
    """Rotate edit types without relying on the checker's own search strategy."""
    pos = len(word) // 2
    before, current, after = word[:pos], word[pos], word[pos + 1:]
    other = "а" if current != "а" else "о"
    return (
        before + after[0] + current + after[1:],
        before + other + after,
        before + after,
        before + other + current + after,
    )[i % 4]


def oov_stream(cache: Path, words: list[str]) -> dict[str, list[str]]:
    """No known substitutions, duplicate nonwords or partial batches."""
    with Path(f"{cache}.idx").open("rb") as index:
        buckets, _ = full_index(index, cache)
        tokens = list(dict.fromkeys(
            typo for i, word in enumerate(words)
            if not contains(index, (typo := mutate(word, i)).encode(), buckets)))
    batch = 32
    count = len(tokens) // batch * batch
    if count < 3 * batch:
        raise ValueError("need at least three full bursts of OOV tokens; increase --cases")
    return {
        "short_oov": ["сегодня " + t for t in tokens[:count]],
        "long_oov": ["сегодня " + " ".join(tokens[i:i + batch])
                     for i in range(0, count, batch)],
    }


def process_ticks(pid: int) -> int:
    # Linux /proc stat fields 14/15, after separating PID and a name possibly
    # containing spaces or parentheses. Includes user and kernel CPU time.
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(") ", 1)[1].split()
    return int(fields[11]) + int(fields[12])


def measure(binary: Path, cache: Path, limit: int, texts: list[str],
            expected: list[str | None] | None = None) -> dict:
    command = [binary, "check-jsonl", "--no-config", "--profile", "chat",
               "--morph-lexicon", cache, "--require-production", "--require-indexes",
               "--require-release", "morph-cache-v2", "--max-cached-morph-forms", str(limit)]
    exact = wrong = missed = clean_alerts = alerts = 0
    labels = expected if expected is not None else [None] * len(texts)
    durations = []
    start = time.perf_counter_ns()
    env = dict(os.environ)
    env.pop("ORTHOS_HOME", None)
    with subprocess.Popen(command, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        assert proc.stdin is not None and proc.stdout is not None
        try:
            for i, (text, correction) in enumerate(zip(texts, labels, strict=True)):
                request = (json.dumps({"version": 1, "id": i, "text": text},
                                      ensure_ascii=False) + "\n").encode("utf-8")
                before = time.perf_counter_ns()
                proc.stdin.write(request)
                proc.stdin.flush()
                line = proc.stdout.readline()
                end = time.perf_counter_ns()
                if not line:
                    raise RuntimeError(f"checker exited without a reply to request {i}")
                reply = json.loads(line)
                if (reply.get("id") != i or reply.get("version") != 1 or "error" in reply
                        or not isinstance(reply.get("issues"), list)):
                    raise RuntimeError(f"checker failed on request {i}")
                issues = reply["issues"]
                if not i:
                    start_ticks = process_ticks(proc.pid)
                if expected is None:
                    alerts += len(issues)
                elif correction is None:
                    clean_alerts += bool(issues)
                elif not issues:
                    missed += 1
                elif (len(issues) == 1 and issues[0].get("replacement") == correction
                      and issues[0]["span"] == {"start": 0, "end": len(text.encode("utf-8"))}):
                    exact += 1
                else:
                    wrong += 1
                durations.append((end - (before if i else start)) / 1e6)
            ticks = process_ticks(proc.pid) - start_ticks
            # wait4.ru_maxrss can include the parent Python image at fork.
            # Read the worker's own high-water mark before asking it to exit.
            status_text = Path(f"/proc/{proc.pid}/status").read_text()
            hwm = next(line for line in status_text.splitlines() if line.startswith("VmHWM:"))
            peak_kib = int(hwm.split()[1])
            proc.stdin.close()
            _, status, usage = os.wait4(proc.pid, 0)
            proc.returncode = os.waitstatus_to_exitcode(status)
            if proc.returncode:
                raise RuntimeError(f"checker exited with status {proc.returncode}")
        finally:
            if proc.returncode is None:
                proc.kill()
    metrics = {"alerts": alerts} if expected is None else {
        "exact": exact, "wrong_or_non_unique": wrong, "missed": missed, "clean_alerts": clean_alerts,
    }
    return {
        "requests": len(texts),
        **metrics,
        "startup_including_first_ms": round(durations[0], 3),
        "warm_p50_ms": round(statistics.median(durations[1:]), 3),
        "warm_p95_ms": round(statistics.quantiles(durations[1:], n=100, method="inclusive")[94], 3),
        "warm_max_ms": round(max(durations[1:]), 3),
        "warm_cpu_ms_per_request": round(ticks * 1_000 / os.sysconf("SC_CLK_TCK")
                                         / (len(texts) - 1), 4),
        "cpu_ms_per_request_including_startup": round(
            (usage.ru_utime + usage.ru_stime) * 1_000 / len(texts), 4),
        "peak_rss_mib": round(peak_kib / 1024, 3),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--cases", type=int, default=1024)
    parser.add_argument("--max-cached-morph-forms", type=int, default=256)
    parser.add_argument("--oov-stream", action="store_true",
                        help="also time fresh OOVs in short and dense 32-word messages")
    args = parser.parse_args()
    if sys.platform != "linux":
        parser.error("Linux is required for /proc VmHWM and wait4 CPU time")
    if args.cases < 3 or args.max_cached_morph_forms < 1:
        parser.error("at least 3 cases and a positive cache size are required")
    words, generated, known = sample(args.cache, args.cases)
    streams = oov_stream(args.cache, words) if args.oov_stream else {}
    expected = [None if hit else word for word, hit in zip(words, known, strict=True)]
    limit = args.max_cached_morph_forms
    report = {
        "platform": f"linux-{platform.machine()}",
        "release": "morph-cache-v2", "sample_size": len(words),
        "generated_known": sum(known), "generated_unknown": len(known) - sum(known),
        "cache_limit": limit, "cpu_ticks_per_second": os.sysconf("SC_CLK_TCK"),
    }
    for label, binary in [("baseline", args.baseline), ("candidate", args.binary)]:
        if binary is not None:
            digest = hashlib.sha256()
            with binary.open("rb") as source:
                for chunk in iter(lambda: source.read(64 * 1024), b""):
                    digest.update(chunk)
            report[label] = {
                "sha256": digest.hexdigest(),
                "clean": measure(binary.resolve(), args.cache, limit, words, [None] * len(words)),
                "doubled": measure(binary.resolve(), args.cache, limit, generated, expected),
            }
            for name, texts in streams.items():
                report[label][name] = measure(binary.resolve(), args.cache, limit, texts)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
