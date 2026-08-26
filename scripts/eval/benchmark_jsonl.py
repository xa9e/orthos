#!/usr/bin/env python3
"""Run orthos over normalized JSONL examples and report detection metrics.

This benchmark deliberately evaluates diagnostic behavior, not generative
correction quality. It can run in three modes:
- per-record: one checker process per example, exact but expensive with large dictionaries;
- isolated-batch: one persistent checker process per bounded chunk, while every line remains an independent document;
- batch: joined multi-line documents for exploratory speed, where document/line context can cross record boundaries.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Iterable, Mapping, Sequence

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "import"))
from common import clean_text, read_jsonl, unique_preserve_order  # noqa: E402

MappingLike = Mapping[str, Any]
MAX_EXAMPLE_TEXT = 240
MAX_REPORTED_ISSUES_PER_EXAMPLE = 8
MAX_UNEXPECTED_TARGET_EXAMPLES = 20


def input_sha256(path: Path) -> str:
    """Return a deterministic content digest for the normalized evaluation input."""
    hasher = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            hasher.update(chunk)
    return hasher.hexdigest()


def _exec_script_shard(relative_path: str) -> None:
    shard = Path(__file__).with_name("benchmark_jsonl") / relative_path
    exec(shard.read_text(), globals())

_exec_script_shard("types_and_args.py")
_exec_script_shard("audit.py")
_exec_script_shard("execution.py")
_exec_script_shard("metrics.py")
_exec_script_shard("expectations.py")
_exec_script_shard("occurrence_matching.py")
_exec_script_shard("occurrence_expectations.py")
_exec_script_shard("paired_differential.py")
_exec_script_shard("breakdown_reporting.py")
_exec_script_shard("reporting.py")
_exec_script_shard("gates.py")
_exec_script_shard("main.py")
