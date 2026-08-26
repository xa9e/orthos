from __future__ import annotations

import json
import runpy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BENCHMARK = runpy.run_path(
    str(ROOT / "scripts/eval/benchmark_jsonl.py"),
    run_name="benchmark_breakdown_reporting_test",
)
CheckResult = BENCHMARK["CheckResult"]
build_developer_breakdown = BENCHMARK["build_developer_breakdown"]
exact_rule_expectation_report = BENCHMARK["exact_rule_expectation_report"]
occurrence_expectation_evaluation = BENCHMARK["occurrence_expectation_evaluation"]
render_developer_breakdown_markdown = BENCHMARK["render_developer_breakdown_markdown"]


def record(
    record_id: str,
    *,
    dataset: str,
    dirty: bool = True,
    labels: list[str] | None = None,
    domain: str | None = None,
    expected_issues: list[dict[str, object]] | None = None,
) -> dict[str, object]:
    source = f"bad {record_id}" if dirty else f"clean {record_id}"
    target = f"good {record_id}" if dirty else source
    metadata: dict[str, object] = {}
    if domain is not None:
        metadata["domain"] = domain
    if expected_issues is not None:
        metadata["expected_issues"] = expected_issues
    return {
        "id": record_id,
        "dataset": dataset,
        "source_file": "fixture",
        "input": source,
        "correction": target,
        "targets": [target],
        "edits": [],
        "labels": labels or [],
        "metadata": metadata,
    }


def result(*rules: str, replacement: str | None = None) -> CheckResult:
    issues = []
    for rule in rules:
        issue: dict[str, object] = {
            "rule_id": rule,
            "span": {"start": 0, "end": 3},
        }
        if replacement is not None:
            issue["replacement"] = replacement
        issues.append(issue)
    return CheckResult(
        issue_count=len(issues),
        rule_ids=tuple(rules),
        issues=tuple(issues),
    )


def breakdown(
    records: list[dict[str, object]],
    source_results: list[CheckResult],
    target_results: list[CheckResult],
) -> dict[str, object]:
    occurrence, _ = occurrence_expectation_evaluation(records, source_results)
    exact = exact_rule_expectation_report(records, source_results)
    return build_developer_breakdown(records, source_results, target_results, occurrence, exact)


def test_breakdown_orders_ties_deterministically_and_excludes_tiny_rankings() -> None:
    records = []
    sources = []
    targets = []
    for dataset in ("beta", "alpha"):
        for index in range(3):
            records.append(record(f"{dataset}/{index}", dataset=dataset, labels=["spelling"]))
            sources.append(result("ru.orthography.fixture"))
            targets.append(result())
    records.append(record("tiny/0", dataset="tiny", labels=["spelling"]))
    sources.append(result("ru.orthography.fixture"))
    targets.append(result())

    first = breakdown(records, sources, targets)
    second = breakdown(list(reversed(records)), list(reversed(sources)), list(reversed(targets)))

    assert json.dumps(first, sort_keys=True) == json.dumps(second, sort_keys=True)
    dataset_rows = first["dimensions"]["dataset"]
    assert [row["value"] for row in dataset_rows] == ["alpha", "beta", "tiny"]

    strong_datasets = [
        item["value"] for item in first["rankings"]["strong"] if item["dimension"] == "dataset"
    ]
    assert strong_datasets == ["alpha", "beta"]
    assert "tiny" not in strong_datasets


def test_breakdown_null_metrics_render_as_na_with_support() -> None:
    records = [record(f"clean/{index}", dataset="clean", dirty=False) for index in range(3)]
    empty = [result(), result(), result()]

    report = breakdown(records, empty, empty)
    detection = report["overall"]["detection"]
    assert detection["precision_proxy"] == {
        "value": None,
        "numerator": 0,
        "denominator": 0,
        "support": 0,
    }
    assert detection["recall_proxy"]["value"] is None
    assert detection["clean_source_trigger_rate"] == {
        "value": 0.0,
        "numerator": 0,
        "denominator": 3,
        "support": 3,
    }
    assert report["overall"]["correction"]["replacement_accuracy"]["value"] is None

    markdown = render_developer_breakdown_markdown(report)
    assert "N/A (0/0)" in markdown
    assert "0.0% (0/3)" in markdown


def test_breakdown_reports_correction_only_when_evaluable() -> None:
    expected = [
        {
            "start": 0,
            "end": 3,
            "rule_ids_any_of": ["ru.orthography.fixture"],
            "replacement_any_of": ["good correction/0"],
        }
    ]
    records = [
        record(
            "correction/0",
            dataset="correction",
            expected_issues=expected,
        )
    ]
    sources = [result("ru.orthography.fixture", replacement="good correction/0")]
    targets = [result()]

    report = breakdown(records, sources, targets)
    correction = report["overall"]["correction"]
    assert correction["replacement_accuracy"] == {
        "value": 1.0,
        "numerator": 1,
        "denominator": 1,
        "support": 1,
    }
    rule = next(row for row in report["dimensions"]["rule"] if row["value"] == "ru.orthography.fixture")
    assert rule["correction"]["replacement_accuracy"]["value"] == 1.0
    assert rule["detection"]["precision"]["support"] == 1
    assert rule["detection"]["recall"]["support"] == 1


def test_breakdown_high_fp_and_fn_rankings_use_support_and_stable_ties() -> None:
    records = []
    sources = []
    targets = []
    for index in range(3):
        records.append(record(f"noisy/{index}", dataset="noisy"))
        sources.append(result("ru.grammar.noisy"))
        targets.append(result("ru.grammar.noisy"))
    for index in range(3):
        records.append(record(f"missy/{index}", dataset="missy"))
        sources.append(result())
        targets.append(result())
    records.append(record("tiny-fp/0", dataset="tiny-fp"))
    sources.append(result("ru.grammar.tiny"))
    targets.append(result("ru.grammar.tiny"))

    report = breakdown(records, sources, targets)
    fp_datasets = [
        item["value"]
        for item in report["rankings"]["high_false_positive"]
        if item["dimension"] == "dataset"
    ]
    fn_datasets = [
        item["value"]
        for item in report["rankings"]["high_false_negative"]
        if item["dimension"] == "dataset"
    ]
    assert fp_datasets == ["noisy"]
    assert fn_datasets == ["missy"]
    assert "tiny-fp" not in fp_datasets
