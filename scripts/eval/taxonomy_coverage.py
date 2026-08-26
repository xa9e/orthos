#!/usr/bin/env python3
"""Report semantic task-family and rule expectation coverage for eval JSONL fixtures."""
from __future__ import annotations

import argparse
import json
import re
import statistics
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Iterable, Mapping, Sequence


def _exec_script_shard(relative_path: str) -> None:
    shard = Path(__file__).with_name("taxonomy_coverage") / relative_path
    exec(shard.read_text(encoding="utf-8"), globals())


_exec_script_shard("core.py")
_exec_script_shard("report.py")
_exec_script_shard("cli.py")


if __name__ == "__main__":
    raise SystemExit(main())
