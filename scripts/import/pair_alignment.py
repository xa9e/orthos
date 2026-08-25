#!/usr/bin/env python3
"""UTF-8-byte alignment helpers for paired clean/corrupted evaluation data."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class PairedEditSpan:
    start: int
    end: int
    corrupted_fragment: str
    replacement: str
    method: str


def utf8_offset(text: str, character_index: int) -> int:
    return len(text[:character_index].encode("utf-8"))


def exact_fragment_replacement_span(
    corrupted: str,
    corrupted_fragment: str,
    clean: str,
    clean_fragment: str,
) -> PairedEditSpan | None:
    """Find one local fragment replacement that reconstructs clean exactly.

    RuBLiMP metadata occasionally carries soft hyphens absent from the sentence
    surface and sometimes lowercases a sentence-initial target word. Those two
    metadata-only differences are normalized here without changing sentence
    offsets.
    """
    bad_variants = _fragment_variants(corrupted_fragment)
    good_variants = _fragment_variants(clean_fragment)
    candidates: list[tuple[int, int, str, str]] = []
    corrupted_folded = corrupted.casefold()
    for bad in bad_variants:
        if not bad:
            continue
        folded_bad = bad.casefold()
        search_start = 0
        while True:
            index = corrupted_folded.find(folded_bad, search_start)
            if index < 0:
                break
            end = index + len(bad)
            actual_bad = corrupted[index:end]
            if actual_bad.casefold() == folded_bad:
                for good in good_variants:
                    if corrupted[:index] + good + corrupted[end:] == clean:
                        candidates.append((index, end, actual_bad, good))
            search_start = index + 1
    unique = {(start, end, bad, good) for start, end, bad, good in candidates}
    if len(unique) != 1:
        return None
    char_start, char_end, actual_bad, actual_good = next(iter(unique))
    return PairedEditSpan(
        start=utf8_offset(corrupted, char_start),
        end=utf8_offset(corrupted, char_end),
        corrupted_fragment=actual_bad,
        replacement=actual_good,
        method="exact_fragment_replacement",
    )


def _fragment_variants(fragment: str) -> tuple[str, ...]:
    values = [fragment]
    without_soft_hyphen = fragment.replace("\u00ad", "")
    if without_soft_hyphen != fragment:
        values.append(without_soft_hyphen)
    return tuple(dict.fromkeys(values))


def single_contiguous_edit_span(corrupted: str, clean: str) -> PairedEditSpan | None:
    """Return the minimal single contiguous replacement turning corrupted into clean."""
    if corrupted == clean:
        return None
    prefix = 0
    limit = min(len(corrupted), len(clean))
    while prefix < limit and corrupted[prefix] == clean[prefix]:
        prefix += 1

    suffix = 0
    corrupted_remaining = len(corrupted) - prefix
    clean_remaining = len(clean) - prefix
    suffix_limit = min(corrupted_remaining, clean_remaining)
    while (
        suffix < suffix_limit
        and corrupted[len(corrupted) - 1 - suffix] == clean[len(clean) - 1 - suffix]
    ):
        suffix += 1

    corrupted_end = len(corrupted) - suffix if suffix else len(corrupted)
    clean_end = len(clean) - suffix if suffix else len(clean)
    return PairedEditSpan(
        start=utf8_offset(corrupted, prefix),
        end=utf8_offset(corrupted, corrupted_end),
        corrupted_fragment=corrupted[prefix:corrupted_end],
        replacement=clean[prefix:clean_end],
        method="minimal_contiguous_diff",
    )
