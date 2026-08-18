#!/usr/bin/env python3
"""Small repository health checks for local development."""

from __future__ import annotations

import argparse
import os
import re
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable, Sequence

try:
    from .project_health_ci import ci_workflow_errors
    from .project_health_links import relative_markdown_link_errors
except ImportError:  # direct `python scripts/dev/project_health.py`
    from project_health_ci import ci_workflow_errors
    from project_health_links import relative_markdown_link_errors

CHECKED_SUFFIXES = {
    ".rs",
    ".py",
    ".md",
    ".yaml",
    ".yml",
    ".toml",
    ".json",
    ".txt",
    ".tsv",
}
IGNORED_PARTS = {".git", "target", "reports", "__pycache__", ".pytest_cache", ".venv", "venv"}
OVERSIZED_FILE_ALLOWLIST = {
    Path("data/lexicon/demo_morph.tsv"),
    # Machine schema is data/contract rather than implementation source; keep it
    # pretty-printed for review even when the explicit shape exceeds the source-line budget.
    Path("data/protocol/orthos-machine-v1.schema.json"),
}
BAD_LOCK_CHECKSUM = "Could not get crate checksum"
ONBOARDING_MARKERS = {
    "README.md": (
        "./scripts/setup/quickstart.sh",
        "orthos check ",
        "orthos check-tree ",
        "orthos morph-install",
        "orthos init",
        "orthos doctor",
        "orthos machine-info",
        "orthos protocol-schema",
    ),
    "README.ru.md": (
        "./scripts/setup/quickstart.sh",
        "orthos check ",
        "orthos check-tree ",
        "orthos morph-install",
        "orthos init",
        "orthos doctor",
        "orthos machine-info",
        "orthos protocol-schema",
    ),
}
REQUIRED_ONBOARDING_PATHS = (
    Path("docs/PROJECT_CONFIG.md"),
    Path("docs/PROJECT_CONFIG.ru.md"),
    Path("docs/CI_INTEGRATION.md"),
    Path("docs/CI_INTEGRATION.ru.md"),
    Path("docs/AUTOMATION.md"),
    Path("docs/AUTOMATION.ru.md"),
    Path("scripts/setup/quickstart.sh"),
    Path("scripts/setup/install_morph_cache.sh"),
)
RUST_INCLUDE_STR_RE = re.compile(r'include_str!\(\s*"([^"]+)"\s*\)')
RUST_ITEM_STARTS = (
    "fn ",
    "pub fn ",
    "mod ",
    "pub mod ",
    "struct ",
    "pub struct ",
    "enum ",
    "pub enum ",
    "impl ",
    "trait ",
    "pub trait ",
    "type ",
    "pub type ",
    "const ",
    "pub const ",
    "static ",
    "pub static ",
    "use ",
    "pub use ",
    "macro_rules!",
)

@dataclass(frozen=True)
class OversizedFile:
    path: Path
    line_count: int

def is_checked_file(path: Path) -> bool:
    return path.is_file() and path.suffix in CHECKED_SUFFIXES

def is_ignored(path: Path) -> bool:
    return any(part in IGNORED_PARTS for part in path.parts)


def count_lines(path: Path) -> int:
    with path.open("r", encoding="utf-8", errors="ignore") as fh:
        return sum(1 for _ in fh)


def find_oversized_files(root: Path, limit: int) -> list[OversizedFile]:
    oversized = []
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root)
        if is_ignored(relative) or not is_checked_file(path):
            continue
        if relative in OVERSIZED_FILE_ALLOWLIST:
            continue
        line_count = count_lines(path)
        if line_count > limit:
            oversized.append(OversizedFile(relative, line_count))
    return oversized



def text_integrity_errors(root: Path) -> list[str]:
    errors: list[str] = []
    for path in sorted(root.rglob("*")):
        relative = path.relative_to(root)
        if is_ignored(relative) or not is_checked_file(path):
            continue
        data = path.read_bytes()
        if b"\0" in data:
            errors.append(
                f"{relative}: contains an embedded NUL byte; keep source/config files textual"
            )
        try:
            data.decode("utf-8")
        except UnicodeDecodeError as error:
            errors.append(
                f"{relative}: invalid UTF-8 at byte {error.start}; source/config files must be UTF-8"
            )
    return errors


def embedded_nul_errors(root: Path) -> list[str]:
    return [error for error in text_integrity_errors(root) if "embedded NUL" in error]


def invalid_utf8_errors(root: Path) -> list[str]:
    return [error for error in text_integrity_errors(root) if "invalid UTF-8" in error]


def cargo_lock_errors(root: Path, require_lock: bool) -> list[str]:
    lock = root / "Cargo.lock"
    if not lock.exists():
        if require_lock:
            return ["Cargo.lock is missing; run `cargo generate-lockfile`."]
        return []
    content = lock.read_text(encoding="utf-8", errors="ignore")
    if BAD_LOCK_CHECKSUM in content:
        return [
            "Cargo.lock contains placeholder crate checksums; remove it and run "
            "`cargo generate-lockfile`."
        ]
    return []


def rust_include_str_errors(root: Path) -> list[str]:
    errors = []
    src = root / "src"
    if not src.exists():
        return errors
    for path in sorted(src.rglob("*.rs")):
        content = path.read_text(encoding="utf-8", errors="ignore")
        for match in RUST_INCLUDE_STR_RE.finditer(content):
            raw_target = match.group(1)
            if raw_target.startswith(("/", "env!", "$")):
                continue
            target = (path.parent / raw_target).resolve()
            try:
                target.relative_to(root.resolve())
            except ValueError:
                errors.append(f"{path.relative_to(root)} includes outside repo: {raw_target}")
                continue
            if not target.exists():
                errors.append(f"{path.relative_to(root)} has missing include_str target: {raw_target}")
    return errors


def dangling_rust_attribute_errors(root: Path) -> list[str]:
    errors = []
    src = root / "src"
    if not src.exists():
        return errors
    for path in sorted(src.rglob("*.rs")):
        lines = path.read_text(encoding="utf-8", errors="ignore").splitlines()
        cursor = len(lines) - 1
        while cursor >= 0 and not lines[cursor].strip():
            cursor -= 1
        if cursor >= 0 and lines[cursor].strip().startswith("#["):
            errors.append(f"{path.relative_to(root)}:{cursor + 1} has dangling Rust attribute")
    return errors


def onboarding_errors(root: Path) -> list[str]:
    errors: list[str] = []
    for relative in REQUIRED_ONBOARDING_PATHS:
        path = root / relative
        if not path.is_file():
            errors.append(f"{relative}: required onboarding file is missing")
    for relative in (Path("scripts/setup/quickstart.sh"), Path("scripts/setup/install_morph_cache.sh")):
        path = root / relative
        if os.name != "nt" and path.is_file() and not path.stat().st_mode & 0o111:
            errors.append(f"{relative}: setup script is not executable")
    for relative, markers in ONBOARDING_MARKERS.items():
        path = root / relative
        if not path.is_file():
            errors.append(f"{relative}: required onboarding document is missing")
            continue
        text = path.read_text(encoding="utf-8", errors="ignore")
        for marker in markers:
            if marker not in text:
                errors.append(f"{relative}: onboarding marker is missing: {marker}")
    return errors



def pytest_discovery_errors(root: Path) -> list[str]:
    path = root / "pytest.ini"
    if not path.is_file():
        return ["pytest.ini: missing; pytest may recurse into cargo package copies below target/"]
    text = path.read_text(encoding="utf-8", errors="ignore")
    errors: list[str] = []
    if "testpaths = tests" not in text:
        errors.append("pytest.ini: expected `testpaths = tests`")
    norecurse = next(
        (line for line in text.splitlines() if line.strip().startswith("norecursedirs =")),
        "",
    )
    values = norecurse.split("=", 1)[1].split() if "=" in norecurse else []
    if "target" not in values:
        errors.append("pytest.ini: target must be excluded from recursive test discovery")
    return errors


def license_metadata_errors(root: Path) -> list[str]:
    cargo = root / "Cargo.toml"
    license_path = root / "LICENSE"
    if not cargo.is_file():
        return []
    cargo_text = cargo.read_text(encoding="utf-8", errors="ignore")
    if 'license = "AGPL-3.0-or-later"' not in cargo_text:
        return []
    if not license_path.is_file():
        return ["LICENSE: missing for Cargo.toml AGPL-3.0-or-later metadata"]
    license_text = license_path.read_text(encoding="utf-8", errors="ignore")
    if "GNU AFFERO GENERAL PUBLIC LICENSE" not in license_text.upper():
        return ["LICENSE: does not look like the declared GNU Affero GPL license text"]
    return []

def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--line-limit", type=int, default=300)
    parser.add_argument("--require-cargo-lock", action="store_true")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    root = args.root.resolve()
    errors: list[str] = []

    oversized = find_oversized_files(root, args.line_limit)
    for item in oversized:
        errors.append(f"{item.path}: {item.line_count} lines > {args.line_limit}")

    errors.extend(text_integrity_errors(root))
    errors.extend(cargo_lock_errors(root, args.require_cargo_lock))
    errors.extend(rust_include_str_errors(root))
    errors.extend(dangling_rust_attribute_errors(root))
    errors.extend(onboarding_errors(root))
    errors.extend(ci_workflow_errors(root))
    errors.extend(relative_markdown_link_errors(root, IGNORED_PARTS))
    errors.extend(pytest_discovery_errors(root))
    errors.extend(license_metadata_errors(root))

    if errors:
        for error in errors:
            print(f"ERROR: {error}")
        return 1

    print(f"OK: project health checks passed for {root}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
