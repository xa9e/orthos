#!/usr/bin/env python3
"""Shared M2 token/edit helpers with Orthos-compatible UTF-8 byte spans."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Iterable, Mapping, Sequence

NO_SPACE_BEFORE = frozenset({",", ".", ":", ";", "!", "?", "%", "»", ")", "]", "}"})
NO_SPACE_AFTER = frozenset({"«", "(", "[", "{"})
DASH_TOKENS = frozenset({"—", "–", "‒"})


@dataclass(frozen=True)
class DetokenizedM2:
    text: str
    token_byte_spans: tuple[tuple[int, int], ...]


def detokenize_tokens(tokens: Sequence[str]) -> DetokenizedM2:
    parts: list[str] = []
    spans: list[tuple[int, int]] = []
    byte_offset = 0
    previous = ""
    for index, token in enumerate(tokens):
        needs_space = index > 0 and token not in NO_SPACE_BEFORE and previous not in NO_SPACE_AFTER
        if token in DASH_TOKENS or previous in DASH_TOKENS:
            needs_space = index > 0
        if needs_space:
            parts.append(" ")
            byte_offset += 1
        start = byte_offset
        parts.append(token)
        byte_offset += len(token.encode("utf-8"))
        spans.append((start, byte_offset))
        previous = token
    return DetokenizedM2("".join(parts), tuple(spans))


def m2_token_span_to_bytes(
    detokenized: DetokenizedM2,
    start: int,
    end: int,
) -> tuple[int, int]:
    token_count = len(detokenized.token_byte_spans)
    if start < 0 or end < start or end > token_count:
        raise ValueError(f"invalid M2 token span {start}:{end} for {token_count} tokens")
    if start == end:
        if start == token_count:
            position = len(detokenized.text.encode("utf-8"))
        else:
            position = detokenized.token_byte_spans[start][0]
        return position, position
    return detokenized.token_byte_spans[start][0], detokenized.token_byte_spans[end - 1][1]


def correction_tokens(value: Any) -> list[str]:
    text = "" if value is None else str(value).strip()
    if text in {"", "-NONE-", "None"}:
        return []
    return text.split()


def correction_surface(value: Any) -> str:
    return detokenize_tokens(correction_tokens(value)).text


def apply_token_edits(tokens: Sequence[str], edits: Iterable[Mapping[str, Any]]) -> str:
    current = list(tokens)
    normalized = [
        (int(edit["token_start"]), int(edit["token_end"]), correction_tokens(edit.get("correction")))
        for edit in edits
    ]
    for start, end, replacement in sorted(normalized, key=lambda item: (item[0], item[1]), reverse=True):
        current[start:end] = replacement
    return detokenize_tokens(current).text
