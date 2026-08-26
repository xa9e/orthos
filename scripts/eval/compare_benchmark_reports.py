#!/usr/bin/env python3
"""Compare two machine-readable benchmark reports without requiring a fixed schema."""

from __future__ import annotations

import argparse
from collections import Counter, defaultdict
from dataclasses import dataclass
import fnmatch
import json
import math
from pathlib import Path
import re
from typing import Any, Mapping, Sequence

DIMENSIONS = ("dataset", "domain", "label", "task", "rule")
DIMENSION_ORDER = {name: index for index, name in enumerate(DIMENSIONS)}
SCHEMA_VERSION = 1
MISSING = object()

LOWER_IS_BETTER_PATTERNS = (
    r"(?:^|_)(?:fp|fpr|fn|fnr)(?:$|_)",
    r"false_positive",
    r"false_negative",
    r"error_rate",
    r"failure_rate",
    r"latency",
    r"runtime",
    r"duration",
    r"time_ms",
    r"milliseconds",
    r"memory",
)
HIGHER_IS_BETTER_PATTERNS = (
    r"precision",
    r"recall",
    r"(?:^|_)f(?:0_?5|1|2)(?:$|_)",
    r"f_score",
    r"fscore",
    r"accuracy",
    r"specificity",
    r"hit_rate",
    r"pass_rate",
    r"coverage",
    r"true_positive_rate",
    r"(?:^|_)tpr(?:$|_)",
    r"success_rate",
)


@dataclass(frozen=True)
class MetricLeaf:
    path: tuple[str, ...]
    metric: str
    slices: tuple[tuple[str, str], ...]
    value: Any

    @property
    def path_text(self) -> str:
        return ".".join(self.path)

    @property
    def slices_dict(self) -> dict[str, str]:
        return dict(self.slices)


@dataclass(frozen=True)
class Threshold:
    pattern: str
    limit: float


def normalize_name(value: str) -> str:
    value = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", value)
    return re.sub(r"[^a-zA-Z0-9]+", "_", value).strip("_").lower()


def is_number(value: Any) -> bool:
    return (
        isinstance(value, (int, float))
        and not isinstance(value, bool)
        and math.isfinite(float(value))
    )


def clean_float(value: float) -> float:
    if value == 0:
        return 0.0
    return round(float(value), 12)


def json_pointer(path: Sequence[str]) -> str:
    escaped = [segment.replace("~", "~0").replace("/", "~1") for segment in path]
    return "/" + "/".join(escaped)


def dimension_for_container(key: str) -> str | None:
    """Infer the slice dimension of a mapping/list container from its key.

    The heuristic intentionally uses structure plus names rather than a report schema.  When a
    composite name contains multiple dimensions (for example ``issues_by_dataset_label``), the
    last named dimension is used because it is the closest descriptor of the immediate map keys.
    """

    norm = normalize_name(key)
    matches: list[tuple[int, str]] = []

    # Composite containers such as ``metrics_by_dataset_domain`` describe the immediate
    # map keys with the last dimension after ``by``/``per``.
    marker_match = re.search(r"(?:^|_)(?:by|per)_", norm)
    if marker_match:
        suffix_start = marker_match.end()
        suffix = norm[suffix_start:]
        for dimension in DIMENSIONS:
            token_match = re.search(rf"(?:^|_){dimension}(?:s)?(?:_|$)", suffix)
            if token_match:
                matches.append((suffix_start + token_match.start(), dimension))

    for dimension in DIMENSIONS:
        patterns = (
            rf"(?:^|_)by_{dimension}(?:_|$)",
            rf"(?:^|_)per_{dimension}(?:_|$)",
            rf"(?:^|_){dimension}_breakdown(?:_|$)",
            rf"(?:^|_){dimension}_metrics(?:_|$)",
            rf"(?:^|_)metrics_{dimension}(?:_|$)",
        )
        for pattern in patterns:
            match = re.search(pattern, norm)
            if match:
                matches.append((match.start(), dimension))
        if norm in {dimension, f"{dimension}s"}:
            matches.append((0, dimension))
    if not matches:
        return None
    return max(matches, key=lambda item: (item[0], DIMENSION_ORDER[item[1]]))[1]


def metric_name_for_direct_slice(container_key: str) -> str:
    norm = normalize_name(container_key)
    stripped = re.sub(r"_(?:by|per)_.+$", "", norm)
    stripped = re.sub(r"_(?:dataset|domain|label|task|rule)(?:s)?$", "", stripped)
    return stripped or "value"


def scalar_identity(value: Any) -> str | None:
    if isinstance(value, str) and value:
        return value
    if is_number(value):
        return str(value)
    return None


def explicit_slices(obj: Mapping[str, Any]) -> dict[str, str]:
    result: dict[str, str] = {}
    for dimension in DIMENSIONS:
        if dimension in obj:
            identity = scalar_identity(obj[dimension])
            if identity is not None:
                result[dimension] = identity
    return result


def extract_metrics(report: Any) -> tuple[dict[tuple[str, ...], MetricLeaf], dict[str, set[str]]]:
    leaves: dict[tuple[str, ...], MetricLeaf] = {}
    slices_seen: dict[str, set[str]] = {dimension: set() for dimension in DIMENSIONS}

    def record(path: tuple[str, ...], metric: str, slices: Mapping[str, str], value: Any) -> None:
        if not (value is None or is_number(value)):
            return
        stable_slices = tuple(sorted(slices.items(), key=lambda item: DIMENSION_ORDER[item[0]]))
        leaves[path] = MetricLeaf(path=path, metric=metric, slices=stable_slices, value=value)
        for dimension, slice_name in stable_slices:
            slices_seen[dimension].add(slice_name)

    def walk(value: Any, path: tuple[str, ...], slices: dict[str, str], direct_metric: str | None = None) -> None:
        if isinstance(value, Mapping):
            local_slices = dict(slices)
            identities = explicit_slices(value)
            for dimension, slice_name in identities.items():
                local_slices[dimension] = slice_name
                slices_seen[dimension].add(slice_name)

            for raw_key in sorted(value, key=lambda item: str(item)):
                key = str(raw_key)
                child = value[raw_key]
                if key in identities and scalar_identity(child) == identities[key]:
                    continue
                dimension = dimension_for_container(key) if isinstance(child, (Mapping, list)) else None
                if dimension is not None and isinstance(child, Mapping):
                    for raw_slice in sorted(child, key=lambda item: str(item)):
                        slice_name = str(raw_slice)
                        child_value = child[raw_slice]
                        child_slices = dict(local_slices)
                        child_slices[dimension] = slice_name
                        slices_seen[dimension].add(slice_name)
                        child_path = path + (key, slice_name)
                        if child_value is None or is_number(child_value):
                            record(
                                child_path,
                                metric_name_for_direct_slice(key),
                                child_slices,
                                child_value,
                            )
                        else:
                            walk(child_value, child_path, child_slices)
                    continue
                walk(child, path + (key,), local_slices)
            return

        if isinstance(value, list):
            identities: list[tuple[tuple[str, str], ...] | None] = []
            for item in value:
                if not isinstance(item, Mapping):
                    identities.append(None)
                    continue
                found = explicit_slices(item)
                if found:
                    identities.append(
                        tuple(sorted(found.items(), key=lambda pair: DIMENSION_ORDER[pair[0]]))
                    )
                else:
                    identities.append(None)
            identity_keys = [item for item in identities if item is not None]
            use_identity = bool(value) and len(identity_keys) == len(value) and len(set(identity_keys)) == len(identity_keys)
            # Opaque arrays are usually examples, spans, commands, or other payload data rather
            # than metric series.  Compare list records only when they carry stable slice identity.
            if not use_identity:
                return
            for index, item in enumerate(value):
                child_slices = dict(slices)
                if use_identity:
                    assert identities[index] is not None
                    for dimension, slice_name in identities[index]:
                        child_slices[dimension] = slice_name
                        slices_seen[dimension].add(slice_name)
                    component = ",".join(
                        f"{dimension}={slice_name}" for dimension, slice_name in identities[index]
                    )
                else:
                    component = str(index)
                walk(item, path + (component,), child_slices)
            return

        if value is None or is_number(value):
            metric = direct_metric or (path[-1] if path else "value")
            record(path, metric, slices, value)

    walk(report, (), {})
    return leaves, slices_seen


def relative_delta(baseline: float, candidate: float) -> float | None:
    delta = candidate - baseline
    if baseline == 0:
        return 0.0 if candidate == 0 else None
    return clean_float(delta / abs(baseline))


def parse_direction_spec(spec: str) -> tuple[str, str]:
    if "=" not in spec:
        raise argparse.ArgumentTypeError("direction must be PATTERN=higher|lower|neutral")
    pattern, direction = spec.rsplit("=", 1)
    direction = direction.strip().lower()
    aliases = {
        "high": "higher",
        "higher": "higher",
        "higher_is_better": "higher",
        "low": "lower",
        "lower": "lower",
        "lower_is_better": "lower",
        "neutral": "neutral",
        "none": "neutral",
    }
    if not pattern.strip() or direction not in aliases:
        raise argparse.ArgumentTypeError("direction must be PATTERN=higher|lower|neutral")
    return pattern.strip(), aliases[direction]


def pattern_matches(pattern: str, metric: str, path: str, pointer: str = "") -> bool:
    if any(char in pattern for char in "*?["):
        return (
            fnmatch.fnmatchcase(metric, pattern)
            or fnmatch.fnmatchcase(path, pattern)
            or (bool(pointer) and fnmatch.fnmatchcase(pointer, pattern))
        )
    return metric == pattern or path == pattern or (bool(pointer) and pointer == pattern)


def infer_direction(
    metric: str, path: str, overrides: Sequence[tuple[str, str]], pointer: str = ""
) -> str:
    for pattern, direction in reversed(overrides):
        if pattern_matches(pattern, metric, path, pointer):
            return direction
    norm = normalize_name(metric)
    if any(re.search(pattern, norm) for pattern in LOWER_IS_BETTER_PATTERNS):
        return "lower"
    if any(re.search(pattern, norm) for pattern in HIGHER_IS_BETTER_PATTERNS):
        return "higher"
    return "neutral"


def availability(baseline: Any, candidate: Any) -> str:
    if baseline is MISSING and candidate is MISSING:
        return "missing"
    if baseline is MISSING:
        return "baseline_missing"
    if candidate is MISSING:
        return "candidate_missing"
    if baseline is None and candidate is None:
        return "both_null"
    if baseline is None:
        return "baseline_null"
    if candidate is None:
        return "candidate_null"
    if not is_number(baseline) or not is_number(candidate):
        return "non_numeric"
    return "both"


def compare_reports(
    baseline_report: Any,
    candidate_report: Any,
    *,
    absolute_tolerance: float = 0.0,
    relative_tolerance: float = 0.0,
    direction_overrides: Sequence[tuple[str, str]] = (),
    top_n: int = 10,
) -> dict[str, Any]:
    baseline_leaves, baseline_slices = extract_metrics(baseline_report)
    candidate_leaves, candidate_slices = extract_metrics(candidate_report)
    comparisons: list[dict[str, Any]] = []

    for path in sorted(set(baseline_leaves) | set(candidate_leaves)):
        baseline_leaf = baseline_leaves.get(path)
        candidate_leaf = candidate_leaves.get(path)
        exemplar = candidate_leaf or baseline_leaf
        assert exemplar is not None
        baseline = baseline_leaf.value if baseline_leaf is not None else MISSING
        candidate = candidate_leaf.value if candidate_leaf is not None else MISSING
        metric = exemplar.metric
        slices = exemplar.slices_dict
        path_text = ".".join(path)
        pointer = json_pointer(path)
        direction = infer_direction(metric, path_text, direction_overrides, pointer)
        avail = availability(baseline, candidate)
        delta: float | None = None
        rel: float | None = None
        quality_delta: float | None = None

        if avail == "both":
            baseline_num = float(baseline)
            candidate_num = float(candidate)
            delta = clean_float(candidate_num - baseline_num)
            rel = relative_delta(baseline_num, candidate_num)
            unchanged = abs(delta) <= absolute_tolerance
            if rel is not None and abs(rel) <= relative_tolerance:
                unchanged = True
            if unchanged:
                status = "unchanged"
                quality_delta = 0.0
            elif direction == "higher":
                quality_delta = delta
                status = "improvement" if quality_delta > 0 else "regression"
            elif direction == "lower":
                quality_delta = -delta
                status = "improvement" if quality_delta > 0 else "regression"
            else:
                status = "unavailable"
        else:
            status = "unavailable"

        comparisons.append(
            {
                "path": path_text,
                "pointer": pointer,
                "metric": metric,
                "slices": dict(sorted(slices.items(), key=lambda item: DIMENSION_ORDER[item[0]])),
                "baseline": None if baseline is MISSING else baseline,
                "candidate": None if candidate is MISSING else candidate,
                "availability": avail,
                "absolute_delta": delta,
                "relative_delta": rel,
                "direction": direction,
                "status": status,
                "quality_delta": clean_float(quality_delta) if quality_delta is not None else None,
            }
        )

    slice_changes: dict[str, dict[str, list[str]]] = {}
    for dimension in DIMENSIONS:
        before = baseline_slices[dimension]
        after = candidate_slices[dimension]
        if before or after:
            slice_changes[dimension] = {
                "added": sorted(after - before),
                "removed": sorted(before - after),
                "common": sorted(before & after),
            }

    breakdown: dict[str, dict[str, dict[str, Any]]] = {}
    for dimension in DIMENSIONS:
        names = sorted(baseline_slices[dimension] | candidate_slices[dimension])
        if not names:
            continue
        breakdown[dimension] = {}
        for slice_name in names:
            entries = [item for item in comparisons if item["slices"].get(dimension) == slice_name]
            counts = Counter(item["status"] for item in entries)
            if slice_name in candidate_slices[dimension] - baseline_slices[dimension]:
                slice_status = "added"
            elif slice_name in baseline_slices[dimension] - candidate_slices[dimension]:
                slice_status = "removed"
            else:
                slice_status = "common"
            breakdown[dimension][slice_name] = {
                "slice_status": slice_status,
                "counts": {key: counts.get(key, 0) for key in ("regression", "improvement", "unchanged", "unavailable")},
                "metrics": entries,
            }

    overall = [item for item in comparisons if not item["slices"]]
    top_regressions = rank_changes(comparisons, "regression", top_n)
    top_improvements = rank_changes(comparisons, "improvement", top_n)
    tradeoffs = find_tradeoffs(comparisons)
    status_counts = Counter(item["status"] for item in comparisons)

    return {
        "schema_version": SCHEMA_VERSION,
        "settings": {
            "absolute_tolerance": absolute_tolerance,
            "relative_tolerance": relative_tolerance,
            "top_n": top_n,
            "direction_overrides": [f"{pattern}={direction}" for pattern, direction in direction_overrides],
            "relative_delta_policy": "(candidate-baseline)/abs(baseline); null when baseline=0 and candidate!=0",
        },
        "summary": {
            "metrics_total": len(comparisons),
            "regressions": status_counts.get("regression", 0),
            "improvements": status_counts.get("improvement", 0),
            "unchanged": status_counts.get("unchanged", 0),
            "unavailable": status_counts.get("unavailable", 0),
        },
        "overall": overall,
        "breakdown": breakdown,
        "slice_changes": slice_changes,
        "top_regressions": top_regressions,
        "top_improvements": top_improvements,
        "tradeoffs": tradeoffs,
        "comparisons": comparisons,
    }


def rank_changes(comparisons: Sequence[dict[str, Any]], status: str, top_n: int) -> list[dict[str, Any]]:
    def severity(item: dict[str, Any]) -> tuple[float, float, str]:
        rel = item["relative_delta"]
        absolute = item["absolute_delta"]
        impact = abs(float(rel)) if rel is not None else abs(float(absolute or 0.0))
        return (-impact, -(abs(float(absolute)) if absolute is not None else 0.0), item["pointer"])

    selected = [item for item in comparisons if item["status"] == status]
    selected.sort(key=severity)
    return selected[:top_n]


def metric_family(metric: str) -> str | None:
    norm = normalize_name(metric)
    if "recall" in norm:
        return "recall"
    if "precision" in norm:
        return "precision"
    if re.search(r"(?:^|_)fpr(?:$|_)", norm) or "false_positive_rate" in norm:
        return "fpr"
    if re.search(r"(?:^|_)fp(?:$|_)", norm) or "false_positive" in norm:
        return "fp"
    return None


def find_tradeoffs(comparisons: Sequence[dict[str, Any]]) -> list[dict[str, Any]]:
    groups: dict[tuple[tuple[tuple[str, str], ...], str], list[dict[str, Any]]] = defaultdict(list)
    for item in comparisons:
        family = metric_family(item["metric"])
        if family is None:
            continue
        slices_key = tuple(item["slices"].items())
        parent = item["path"].rsplit(".", 1)[0] if "." in item["path"] else ""
        groups[(slices_key, parent)].append(item)

    tradeoffs: list[dict[str, Any]] = []
    for (slices_key, parent), items in sorted(groups.items()):
        recalls = [item for item in items if metric_family(item["metric"]) == "recall" and item["status"] == "improvement"]
        costs = [
            item
            for item in items
            if metric_family(item["metric"]) in {"precision", "fp", "fpr"} and item["status"] == "regression"
        ]
        for recall in sorted(recalls, key=lambda item: item["path"]):
            if costs:
                tradeoffs.append(
                    {
                        "slices": dict(slices_key),
                        "context": parent,
                        "recall_improvement": recall,
                        "cost_regressions": sorted(costs, key=lambda item: item["path"]),
                    }
                )
    return tradeoffs


def parse_threshold(spec: str) -> Threshold:
    if "=" not in spec:
        raise argparse.ArgumentTypeError("threshold must be PATTERN=NONNEGATIVE_VALUE")
    pattern, raw_value = spec.rsplit("=", 1)
    try:
        limit = float(raw_value)
    except ValueError as exc:
        raise argparse.ArgumentTypeError("threshold value must be numeric") from exc
    if not pattern.strip() or not math.isfinite(limit) or limit < 0:
        raise argparse.ArgumentTypeError("threshold must be PATTERN=NONNEGATIVE_VALUE")
    return Threshold(pattern.strip(), limit)


def thresholds_from_config(config: Mapping[str, Any], key: str) -> list[Threshold]:
    raw = config.get(key, {})
    if raw is None:
        return []
    if not isinstance(raw, Mapping):
        raise ValueError(f"gate config {key!r} must be an object mapping patterns to limits")
    result: list[Threshold] = []
    for pattern in sorted(raw):
        value = raw[pattern]
        if not is_number(value) or float(value) < 0:
            raise ValueError(f"gate config threshold {key}.{pattern} must be a non-negative number")
        result.append(Threshold(str(pattern), float(value)))
    return result


def threshold_matches(threshold: Threshold, item: Mapping[str, Any]) -> bool:
    return pattern_matches(
        threshold.pattern, str(item["metric"]), str(item["path"]), str(item["pointer"])
    )


def regression_magnitude(item: Mapping[str, Any], relative: bool) -> float | None:
    if item["status"] in {"improvement", "unchanged"}:
        return 0.0
    if item["status"] != "regression":
        return None
    if relative:
        rel = item["relative_delta"]
        if rel is None:
            return None
        return abs(float(rel))
    quality_delta = item["quality_delta"]
    return None if quality_delta is None else abs(float(quality_delta))


def evaluate_gate(
    comparisons: Sequence[dict[str, Any]],
    *,
    fail_on_regression: bool,
    absolute_thresholds: Sequence[Threshold],
    relative_thresholds: Sequence[Threshold],
) -> dict[str, Any]:
    enabled = bool(fail_on_regression or absolute_thresholds or relative_thresholds)
    checks: list[dict[str, Any]] = []
    failures: list[str] = []
    covered_pointers: set[str] = set()

    for kind, thresholds, relative in (
        ("max_absolute_regression", absolute_thresholds, False),
        ("max_relative_regression", relative_thresholds, True),
    ):
        for threshold in thresholds:
            matches = [item for item in comparisons if threshold_matches(threshold, item)]
            if not matches:
                message = f"{kind} pattern {threshold.pattern!r} matched no metrics"
                failures.append(message)
                checks.append(
                    {
                        "kind": kind,
                        "pattern": threshold.pattern,
                        "limit": threshold.limit,
                        "path": None,
                        "observed_regression": None,
                        "passed": False,
                        "reason": "no_match",
                    }
                )
                continue
            for item in matches:
                covered_pointers.add(item["pointer"])
                observed = regression_magnitude(item, relative)
                passed = observed is not None and observed <= threshold.limit
                reason = None
                if observed is None:
                    reason = "unavailable"
                elif not passed:
                    reason = "threshold_exceeded"
                checks.append(
                    {
                        "kind": kind,
                        "pattern": threshold.pattern,
                        "limit": threshold.limit,
                        "path": item["path"],
                        "pointer": item["pointer"],
                        "metric": item["metric"],
                        "slices": item["slices"],
                        "observed_regression": clean_float(observed) if observed is not None else None,
                        "passed": passed,
                        "reason": reason,
                    }
                )
                if not passed:
                    observed_text = "unavailable" if observed is None else f"{observed:.12g}"
                    failures.append(
                        f"{item['path']}: {kind}={observed_text} exceeds/does not satisfy {threshold.limit:.12g}"
                    )

    if fail_on_regression:
        for item in comparisons:
            if item["status"] == "regression" and item["pointer"] not in covered_pointers:
                failures.append(f"{item['path']}: regression is not covered by an allowance threshold")

    checks.sort(key=lambda item: (item["kind"], item["pattern"], item.get("path") or ""))
    failures = sorted(set(failures))
    return {
        "enabled": enabled,
        "passed": not failures,
        "fail_on_regression": fail_on_regression,
        "checks": checks,
        "failures": failures,
    }


def format_number(value: Any) -> str:
    if value is None:
        return "n/a"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        return f"{value:.6g}"
    return str(value)


def format_delta(item: Mapping[str, Any]) -> str:
    delta = item.get("absolute_delta")
    rel = item.get("relative_delta")
    if delta is None:
        return "Δ n/a"
    rel_text = "n/a" if rel is None else f"{float(rel) * 100:+.2f}%"
    return f"Δ {float(delta):+.6g} ({rel_text})"


def scope_text(item: Mapping[str, Any]) -> str:
    slices = item.get("slices", {})
    if not slices:
        return "overall"
    return ", ".join(f"{key}={value}" for key, value in slices.items())


def terminal_summary(diff: Mapping[str, Any], top_n: int) -> str:
    summary = diff["summary"]
    gate = diff["gate"]
    lines = [
        "Benchmark report comparison",
        (
            f"Metrics: {summary['regressions']} regressions, {summary['improvements']} improvements, "
            f"{summary['unchanged']} unchanged, {summary['unavailable']} unavailable"
        ),
    ]
    if gate["enabled"]:
        lines.append(f"Gate: {'PASS' if gate['passed'] else 'FAIL'}")

    overall = diff["overall"]
    if overall:
        lines.append("\nOverall:")
        for item in overall[:20]:
            lines.append(
                f"  {item['status']:11} {item['metric']}: {format_number(item['baseline'])} -> "
                f"{format_number(item['candidate'])}; {format_delta(item)}"
            )
        if len(overall) > 20:
            lines.append(f"  ... {len(overall) - 20} more overall numeric/null metrics in JSON diff")

    if diff["tradeoffs"]:
        lines.append("\nTradeoffs (recall improved while precision/FP/FPR worsened):")
        for tradeoff in diff["tradeoffs"][:top_n]:
            recall = tradeoff["recall_improvement"]
            costs = tradeoff["cost_regressions"]
            cost_text = "; ".join(f"{item['metric']} {format_delta(item)}" for item in costs)
            lines.append(f"  {scope_text(recall)}: {recall['metric']} {format_delta(recall)}; {cost_text}")

    for title, key in (("Top regressions", "top_regressions"), ("Top improvements", "top_improvements")):
        items = diff[key]
        if items:
            lines.append(f"\n{title}:")
            for item in items:
                lines.append(
                    f"  [{scope_text(item)}] {item['metric']}: {format_number(item['baseline'])} -> "
                    f"{format_number(item['candidate'])}; {format_delta(item)}"
                )

    if diff["breakdown"]:
        lines.append("\nBreakdown:")
        for dimension in DIMENSIONS:
            slices = diff["breakdown"].get(dimension)
            if not slices:
                continue
            totals = Counter()
            for data in slices.values():
                totals.update(data["counts"])
            changes = diff["slice_changes"][dimension]
            lines.append(
                f"  {dimension}: {len(slices)} slices; {totals['regression']} regressions, "
                f"{totals['improvement']} improvements; +{len(changes['added'])}/-{len(changes['removed'])} slices"
            )

    changed_slices = [
        (dimension, changes)
        for dimension, changes in diff["slice_changes"].items()
        if changes["added"] or changes["removed"]
    ]
    if changed_slices:
        lines.append("\nAdded/removed slices:")
        for dimension, changes in changed_slices:
            if changes["added"]:
                lines.append(f"  {dimension} added: {', '.join(changes['added'])}")
            if changes["removed"]:
                lines.append(f"  {dimension} removed: {', '.join(changes['removed'])}")

    if gate["failures"]:
        lines.append("\nGate failures:")
        lines.extend(f"  {message}" for message in gate["failures"])
    return "\n".join(lines)


def load_json(path: Path) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise ValueError(f"cannot read JSON report {path}: {exc}") from exc


def load_gate_config(path: Path | None) -> dict[str, Any]:
    if path is None:
        return {}
    config = load_json(path)
    if not isinstance(config, dict):
        raise ValueError("gate config must be a JSON object")
    version = config.get("schema_version", 1)
    if version != 1:
        raise ValueError(f"unsupported gate config schema_version: {version!r}")
    if "fail_on_regression" in config and not isinstance(config["fail_on_regression"], bool):
        raise ValueError("gate config fail_on_regression must be a boolean")
    return config


def nonnegative_float(value: str) -> float:
    try:
        parsed = float(value)
    except ValueError as exc:
        raise argparse.ArgumentTypeError("must be a non-negative number") from exc
    if not math.isfinite(parsed) or parsed < 0:
        raise argparse.ArgumentTypeError("must be a non-negative number")
    return parsed


def nonnegative_int(value: str) -> int:
    try:
        parsed = int(value)
    except ValueError as exc:
        raise argparse.ArgumentTypeError("must be a non-negative integer") from exc
    if parsed < 0:
        raise argparse.ArgumentTypeError("must be a non-negative integer")
    return parsed


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Compare baseline and candidate benchmark JSON reports with schema-agnostic metric discovery."
    )
    parser.add_argument("baseline", type=Path, help="baseline benchmark report JSON")
    parser.add_argument("candidate", type=Path, help="candidate benchmark report JSON")
    parser.add_argument("--json-out", type=Path, help="write deterministic machine-readable diff JSON")
    parser.add_argument("--top-n", type=nonnegative_int, default=10, help="number of top regressions/improvements")
    parser.add_argument("--absolute-tolerance", type=nonnegative_float, default=0.0)
    parser.add_argument("--relative-tolerance", type=nonnegative_float, default=0.0)
    parser.add_argument(
        "--direction",
        action="append",
        type=parse_direction_spec,
        default=[],
        metavar="PATTERN=higher|lower|neutral",
        help="override inferred metric direction; glob patterns are supported and the last match wins",
    )
    parser.add_argument("--gate-config", type=Path, help="JSON gate config with max_*_regression maps")
    parser.add_argument(
        "--max-absolute-regression",
        action="append",
        type=parse_threshold,
        default=[],
        metavar="PATTERN=VALUE",
        help="fail when a matching metric's quality regression exceeds the absolute allowance",
    )
    parser.add_argument(
        "--max-relative-regression",
        action="append",
        type=parse_threshold,
        default=[],
        metavar="PATTERN=VALUE",
        help="fail when a matching metric's quality regression exceeds the relative allowance",
    )
    parser.add_argument(
        "--fail-on-regression",
        action="store_true",
        help="gate all regressions; thresholds act as explicit allowances for matching metrics",
    )
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        baseline = load_json(args.baseline)
        candidate = load_json(args.candidate)
        gate_config = load_gate_config(args.gate_config)
        absolute_thresholds = thresholds_from_config(gate_config, "max_absolute_regression") + list(
            args.max_absolute_regression
        )
        relative_thresholds = thresholds_from_config(gate_config, "max_relative_regression") + list(
            args.max_relative_regression
        )
        fail_on_regression = bool(gate_config.get("fail_on_regression", False) or args.fail_on_regression)
        diff = compare_reports(
            baseline,
            candidate,
            absolute_tolerance=args.absolute_tolerance,
            relative_tolerance=args.relative_tolerance,
            direction_overrides=args.direction,
            top_n=args.top_n,
        )
        diff["baseline_report"] = str(args.baseline)
        diff["candidate_report"] = str(args.candidate)
        diff["gate"] = evaluate_gate(
            diff["comparisons"],
            fail_on_regression=fail_on_regression,
            absolute_thresholds=absolute_thresholds,
            relative_thresholds=relative_thresholds,
        )
    except ValueError as exc:
        parser.error(str(exc))

    if args.json_out:
        args.json_out.parent.mkdir(parents=True, exist_ok=True)
        args.json_out.write_text(
            json.dumps(diff, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
            encoding="utf-8",
        )
    print(terminal_summary(diff, args.top_n))
    return 0 if diff["gate"]["passed"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
