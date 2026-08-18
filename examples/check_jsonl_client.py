#!/usr/bin/env python3
"""Minimal long-lived Python client for `orthos check-jsonl` protocol v1."""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any




def machine_info(binary: str) -> dict[str, Any]:
    result = subprocess.run(
        [binary, "machine-info"],
        text=True,
        encoding="utf-8",
        capture_output=True,
        check=True,
    )
    info = json.loads(result.stdout)
    protocol = info.get("interfaces", {}).get("check_jsonl", {}).get("protocol_version")
    if info.get("machine_contract_version") != 1 or protocol != 1:
        raise RuntimeError(
            f"unsupported Orthos machine contract/protocol: "
            f"contract={info.get('machine_contract_version')!r}, protocol={protocol!r}"
        )
    return info


@dataclass
class OrthosWorker:
    process: subprocess.Popen[str]
    next_id: int = 1

    @classmethod
    def start(
        cls,
        binary: str,
        *,
        morph_lexicon: Path | None = None,
        profile: str = "default",
        require_production: bool = False,
        require_indexes: bool = False,
        require_release: str | None = None,
    ) -> "OrthosWorker":
        machine_info(binary)
        command = [binary, "check-jsonl", "--no-config", "--profile", profile]
        if morph_lexicon is not None:
            command.extend(["--morph-lexicon", str(morph_lexicon)])
        if require_production:
            command.append("--require-production")
        if require_indexes:
            command.append("--require-indexes")
        if require_release is not None:
            command.extend(["--require-release", require_release])
        process = subprocess.Popen(
            command,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            # Keep operational warnings/errors visible without mixing them into JSONL stdout.
            stderr=None,
            text=True,
            encoding="utf-8",
            bufsize=1,
        )
        return cls(process)

    def check(self, text: str) -> list[dict[str, Any]]:
        if self.process.stdin is None or self.process.stdout is None:
            raise RuntimeError("Orthos pipes are unavailable")
        request_id = self.next_id
        self.next_id += 1
        request = {"version": 1, "id": request_id, "text": text}
        self.process.stdin.write(json.dumps(request, ensure_ascii=False, separators=(",", ":")) + "\n")
        self.process.stdin.flush()

        raw = self.process.stdout.readline()
        if not raw:
            raise RuntimeError(f"Orthos exited before response; status={self.process.poll()}")
        response = json.loads(raw)
        if response.get("version") != 1 or response.get("id") != request_id:
            raise RuntimeError(f"unexpected Orthos response envelope: {response!r}")
        if "error" in response:
            error = response["error"]
            raise RuntimeError(f"Orthos request failed: {error.get('code')}: {error.get('message')}")
        issues = response.get("issues")
        if not isinstance(issues, list):
            raise RuntimeError(f"Orthos response has no issue array: {response!r}")
        return issues

    def close(self) -> None:
        if self.process.stdin is not None:
            self.process.stdin.close()
        status = self.process.wait()
        if status != 0:
            raise RuntimeError(f"Orthos worker exited with status {status}")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="orthos")
    parser.add_argument("--morph-lexicon", type=Path)
    parser.add_argument("--profile", default="default")
    parser.add_argument("--require-production", action="store_true")
    parser.add_argument("--require-indexes", action="store_true")
    parser.add_argument("--require-release")
    parser.add_argument(
        "text",
        nargs="*",
        help="documents to check; if omitted, read all of STDIN as one multiline document",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    documents = args.text or [sys.stdin.read()]
    worker = OrthosWorker.start(
        args.binary,
        morph_lexicon=args.morph_lexicon,
        profile=args.profile,
        require_production=args.require_production,
        require_indexes=args.require_indexes,
        require_release=args.require_release,
    )
    try:
        for index, text in enumerate(documents, 1):
            print(json.dumps({"document": index, "issues": worker.check(text)}, ensure_ascii=False))
    finally:
        worker.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
