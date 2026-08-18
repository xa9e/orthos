"""Relative Markdown-link checks used by project_health.py."""

from __future__ import annotations

import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

LINK_RE = re.compile(r'!?\[[^\]]*\]\(<?([^\s)>]+)>?(?:\s+["\'][^)]*["\'])?\)')


def relative_markdown_link_errors(root: Path, ignored_parts: set[str]) -> list[str]:
    errors: list[str] = []
    resolved_root = root.resolve()
    for path in sorted(root.rglob("*.md")):
        relative = path.relative_to(root)
        if any(part in ignored_parts for part in relative.parts):
            continue
        in_fence = False
        for line_number, line in enumerate(path.read_text(encoding="utf-8", errors="ignore").splitlines(), 1):
            stripped = line.lstrip()
            if stripped.startswith(("```", "~~~")):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            for match in LINK_RE.finditer(line):
                raw = match.group(1)
                parsed = urlsplit(raw)
                if parsed.scheme or raw.startswith("#") or not parsed.path:
                    continue
                target = (path.parent / unquote(parsed.path)).resolve()
                try:
                    target.relative_to(resolved_root)
                except ValueError:
                    continue
                if not target.exists():
                    errors.append(
                        f"{relative}:{line_number}: broken relative Markdown link `{raw}`"
                    )
    return errors
