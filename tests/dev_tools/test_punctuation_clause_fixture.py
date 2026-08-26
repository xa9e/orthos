import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "testdata/fixtures/eval/punctuation_clause_cases.jsonl"
EXPECTED_CATEGORIES = {
    "relative_clause",
    "subordinate_clause",
    "coordinated_clause",
    "complex_conjunction",
    "comma_boundary",
    "nested_clauses",
}


def load_rows() -> list[dict]:
    return [json.loads(line) for line in FIXTURE.read_text(encoding="utf-8").splitlines() if line.strip()]


def apply_gold_edits(source: str, issues: list[dict]) -> str:
    payload = source.encode("utf-8")
    for issue in sorted(issues, key=lambda item: (item["start"], item["end"]), reverse=True):
        start, end = issue["start"], issue["end"]
        replacement = issue["replacement_any_of"][0].encode("utf-8")
        payload = payload[:start] + replacement + payload[end:]
    return payload.decode("utf-8")


def test_punctuation_clause_fixture_is_balanced_precise_and_non_circular() -> None:
    rows = load_rows()
    assert 80 <= len(rows) <= 150
    assert len(rows) % 2 == 0
    assert len({row["id"] for row in rows}) == len(rows)

    dirty = {row["metadata"]["pair_id"]: row for row in rows if "dirty" in row["labels"]}
    controls = {row["metadata"]["pair_id"]: row for row in rows if "clean-control" in row["labels"]}
    assert dirty.keys() == controls.keys()
    assert len(dirty) == 50

    category_counts = Counter(row["metadata"]["phenomenon"] for row in dirty.values())
    assert set(category_counts) == EXPECTED_CATEGORIES
    assert all(count >= 8 for count in category_counts.values())

    for pair_id, row in dirty.items():
        control = controls[pair_id]
        assert row["dataset"] == "punctuation-clause-cases"
        assert row["source_file"] == "testdata/fixtures/eval/punctuation_clause_cases.jsonl"
        assert row["input"] != row["correction"]
        assert row["targets"] == [row["correction"]]
        assert row["metadata"]["paired_control_id"] == control["id"]
        assert control["metadata"]["paired_dirty_id"] == row["id"]
        assert control["input"] == control["correction"] == row["correction"]
        assert control["targets"] == [row["correction"]]
        assert control["metadata"]["expected_issues"] == []
        assert row["metadata"]["span_unit"] == control["metadata"]["span_unit"] == "utf8_bytes"

        issues = row["metadata"]["expected_issues"]
        assert issues
        assert apply_gold_edits(row["input"], issues) == row["correction"]
        source_bytes = row["input"].encode("utf-8")
        for issue in issues:
            assert "rule_ids_any_of" not in issue, "gold must not be adapted to current Orthos rule IDs"
            assert issue["span_tolerance"] == 0
            assert issue["operation"] in {"missing_comma", "extra_comma"}
            assert issue["external_label"].startswith(row["metadata"]["phenomenon"] + "_")
            start, end = issue["start"], issue["end"]
            assert 0 <= start <= end <= len(source_bytes)
            if issue["operation"] == "missing_comma":
                assert start == end
                assert issue["replacement_any_of"] == [","]
            else:
                assert source_bytes[start:end] == b","
                assert issue["replacement_any_of"] == [""]
