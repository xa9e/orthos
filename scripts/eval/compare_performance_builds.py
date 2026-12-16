#!/usr/bin/env python3
"""Compare two release binaries without changing linguistic document boundaries."""

import argparse
import json
import statistics
import subprocess
import time
from pathlib import Path


def run(binary, dictionary, requests, strategy, timeout):
    command = [str(binary), "check-jsonl", "--no-config", "--profile", "strict",
               "--execution-strategy", strategy, "--morph-lexicon", str(dictionary)]
    started = time.perf_counter()
    result = subprocess.run(command, input=requests, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, timeout=timeout, check=True)
    elapsed = time.perf_counter() - started
    output = [json.loads(line) for line in result.stdout.splitlines()]
    if any("error" in item for item in output):
        raise RuntimeError(f"{binary}: JSONL response contains an error")
    return elapsed, output


def requests_for(text, count):
    return "".join(json.dumps({"version": 1, "id": i, "text": text}, ensure_ascii=False)
                   + "\n" for i in range(count)).encode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--dictionary", type=Path,
                        default=Path(__file__).resolve().parents[2] / "data/lexicon/demo_morph.tsv")
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--requests", type=int, default=16)
    parser.add_argument("--sizes", type=int, nargs="+", default=[1, 8, 64])
    parser.add_argument("--timeout", type=float, default=300)
    parser.add_argument("--strategy", choices=["serial", "deterministic-parallel"], default="serial")
    args = parser.parse_args()
    if min(args.repeats, args.requests, *args.sizes) < 1:
        parser.error("counts must be positive")
    binaries = [args.baseline.resolve(strict=True), args.candidate.resolve(strict=True)]
    dictionary = args.dictionary.resolve(strict=True)
    patterns = {
        "prose": "Друзья позвал его. Я незнаю , что делать. Новый приказу присвоили номер.\n",
        "technical": "# Тест\nСервис API работает. `foo.bar()` и [ссылка](https://example.org/a.b).\n",
        "quotes": "Он сказал: «Это (пример).» Потом ушёл. В словаре приведено слово «ехай».\n",
    }
    for label, paragraph in patterns.items():
        for scale in args.sizes:
            text = paragraph * scale
            payload = requests_for(text, args.requests)
            samples = [[], []]
            reference = None
            # Alternate execution order to reduce drift. Each run is a new process,
            # with many independent documents to amortize initialization.
            for repeat in range(args.repeats):
                for i in ([0, 1] if repeat % 2 == 0 else [1, 0]):
                    duration, output = run(binaries[i], dictionary, payload, args.strategy, args.timeout)
                    if len(output) != args.requests:
                        raise RuntimeError(f"{binaries[i]}: unexpected response count")
                    if reference is None:
                        reference = output
                    if output != reference:
                        raise RuntimeError(f"Diagnostic mismatch: {label}, scale={scale}, {binaries[i]}")
                    samples[i].append(duration)
            baseline, candidate = map(statistics.median, samples)
            print(json.dumps({"case": label, "bytes_per_document": len(text.encode()),
                              "requests": args.requests, "baseline_seconds": baseline,
                              "candidate_seconds": candidate, "speedup": baseline / candidate,
                              "candidate_docs_per_second": args.requests / candidate,
                              "diagnostics_equal": True}), flush=True)


if __name__ == "__main__":
    main()
