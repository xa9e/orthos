def issue_character_span(issue: MappingLike) -> tuple[int, int] | None:
    span = issue.get("span")
    if isinstance(span, Mapping):
        start = span.get("start")
        end = span.get("end")
        if (
            isinstance(start, int)
            and not isinstance(start, bool)
            and isinstance(end, int)
            and not isinstance(end, bool)
            and 0 <= start <= end
        ):
            return start, end
    start = issue.get("start")
    end = issue.get("end")
    if (
        isinstance(start, int)
        and not isinstance(start, bool)
        and isinstance(end, int)
        and not isinstance(end, bool)
        and 0 <= start <= end
    ):
        return start, end
    return None


def spans_compatible(
    gold_start: int,
    gold_end: int,
    diagnostic_start: int,
    diagnostic_end: int,
    tolerance: int,
) -> bool:
    if gold_start == gold_end:
        return (
            diagnostic_start - tolerance <= gold_start <= diagnostic_end + tolerance
            or abs(gold_start - diagnostic_start) <= tolerance
            or abs(gold_start - diagnostic_end) <= tolerance
        )
    if diagnostic_start == diagnostic_end:
        return (
            gold_start - tolerance <= diagnostic_start <= gold_end + tolerance
            or abs(diagnostic_start - gold_start) <= tolerance
            or abs(diagnostic_start - gold_end) <= tolerance
        )
    overlap = max(gold_start, diagnostic_start) < min(gold_end, diagnostic_end)
    if overlap:
        return True
    return min(
        abs(gold_start - diagnostic_start),
        abs(gold_start - diagnostic_end),
        abs(gold_end - diagnostic_start),
        abs(gold_end - diagnostic_end),
    ) <= tolerance


def rule_compatible(gold: MappingLike, diagnostic: MappingLike) -> bool:
    rule_ids = gold.get("rule_ids_any_of") or []
    return not rule_ids or clean_text(diagnostic.get("rule_id")) in rule_ids


def expected_issue_matches_diagnostic(
    gold: MappingLike,
    diagnostic: MappingLike,
    *,
    require_rule: bool = True,
) -> bool:
    span = issue_character_span(diagnostic)
    if span is None:
        return False
    if not spans_compatible(
        int(gold["start"]),
        int(gold["end"]),
        span[0],
        span[1],
        int(gold.get("span_tolerance", 0)),
    ):
        return False
    return not require_rule or rule_compatible(gold, diagnostic)


def diagnostic_replacement_correct(
    gold: MappingLike,
    diagnostic: MappingLike,
    record: MappingLike,
) -> bool | None:
    replacements = gold.get("replacement_any_of") or []
    if not replacements:
        return None
    diagnostic_replacement = diagnostic.get("replacement")
    if not isinstance(diagnostic_replacement, str):
        return False
    if diagnostic_replacement in replacements:
        return True
    return diagnostic_replacement_produces_target(record, diagnostic)


def diagnostic_replacement_produces_target(
    record: MappingLike,
    diagnostic: MappingLike,
) -> bool:
    span = issue_character_span(diagnostic)
    replacement = diagnostic.get("replacement")
    source = record.get("input")
    if span is None or not isinstance(replacement, str) or not isinstance(source, str):
        return False
    source_bytes = source.encode("utf-8")
    start, end = span
    if end > len(source_bytes):
        return False
    candidate = source_bytes[:start] + replacement.encode("utf-8") + source_bytes[end:]
    target_values: list[str] = []
    correction = record.get("correction")
    if isinstance(correction, str):
        target_values.append(correction)
    targets = record.get("targets")
    if isinstance(targets, list):
        target_values.extend(value for value in targets if isinstance(value, str))
    return any(candidate == target.encode("utf-8") for target in target_values)


def _match_expected_issues(
    gold_issues: Sequence[MappingLike],
    diagnostics: Sequence[MappingLike],
    record: MappingLike | None = None,
    *,
    require_rule: bool = True,
) -> tuple[list[tuple[int, int]], list[int], list[int]]:
    candidates: list[list[int]] = []
    for gold in gold_issues:
        compatible = [
            index
            for index, diagnostic in enumerate(diagnostics)
            if expected_issue_matches_diagnostic(
                gold, diagnostic, require_rule=require_rule
            )
        ]
        compatible.sort(
            key=lambda index: _expected_issue_match_rank(gold, diagnostics[index], record)
        )
        candidates.append(compatible)

    diagnostic_to_gold: dict[int, int] = {}

    def augment(gold_index: int, seen: set[int]) -> bool:
        for diagnostic_index in candidates[gold_index]:
            if diagnostic_index in seen:
                continue
            seen.add(diagnostic_index)
            previous_gold = diagnostic_to_gold.get(diagnostic_index)
            if previous_gold is None or augment(previous_gold, seen):
                diagnostic_to_gold[diagnostic_index] = gold_index
                return True
        return False

    gold_order = sorted(range(len(gold_issues)), key=lambda index: len(candidates[index]))
    for gold_index in gold_order:
        augment(gold_index, set())

    matches = sorted(
        ((gold_index, diagnostic_index) for diagnostic_index, gold_index in diagnostic_to_gold.items()),
        key=lambda item: item[0],
    )
    matched_gold = {gold for gold, _ in matches}
    matched_diagnostics = {diagnostic for _, diagnostic in matches}
    missing = [index for index in range(len(gold_issues)) if index not in matched_gold]
    unexpected = [index for index in range(len(diagnostics)) if index not in matched_diagnostics]
    return matches, missing, unexpected


def _expected_issue_match_rank(
    gold: MappingLike,
    diagnostic: MappingLike,
    record: MappingLike | None = None,
) -> tuple[int, int, int, int]:
    span = issue_character_span(diagnostic)
    if span is None:
        return (9, 9, 9, 10**9)
    exact_span = int(gold["start"]) == span[0] and int(gold["end"]) == span[1]
    exact_rule = rule_compatible(gold, diagnostic)
    replacement_state = (
        diagnostic_replacement_correct(gold, diagnostic, record)
        if record is not None
        else None
    )
    replacement_rank = 0 if replacement_state is True else 1 if replacement_state is None else 2
    distance = abs(int(gold["start"]) - span[0]) + abs(int(gold["end"]) - span[1])
    return (0 if exact_span else 1, 0 if exact_rule else 1, replacement_rank, distance)

