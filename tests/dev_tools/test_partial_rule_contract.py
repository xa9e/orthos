import runpy
from pathlib import Path

import pytest

BENCHMARK = runpy.run_path(str(Path(__file__).resolve().parents[2] / "scripts/eval/benchmark_jsonl.py"), run_name="contract_tests")
report = BENCHMARK["partial_rule_contract_report"]
CheckResult = BENCHMARK["CheckResult"]


def result(*ids):
    return CheckResult(len(ids), tuple(ids), ())


def test_partial_contract_does_not_credit_unrelated_diagnostics():
    records = [
        {"id": "a", "expectations": {"input_must_trigger": ["r1", "r1"], "input_must_not_trigger": ["r2"], "correction_silent_rules": ["r1"]}},
        {"id": "b", "expectations": {"input_must_trigger": ["r3"], "correction_silent_rules": ["r3"]}},
        {"id": "c", "metadata": {}},
    ]
    output = report(records, [result("other", "r2"), result("r3"), result()], [result(), result("r3"), result()])
    assert output["required_rule_hits"] == 1
    assert output["required_rule_pairs"] == 2
    assert output["required_rule_recall"] == 0.5
    assert output["forbidden_rule_pairs"] == 3
    assert output["forbidden_rule_violations"] == 2
    assert output["fully_matched_records"] == 0
    assert len(output["failures"]) == 3


def test_no_contract_is_not_a_perfect_score():
    assert report([{"id": "a"}], [result()], [result()]) is None


def test_rejects_invalid_and_truncated_input():
    with pytest.raises(ValueError, match="counts"):
        report([{}], [], [])
    with pytest.raises(ValueError, match="nonempty"):
        report([{"id": "a", "expectations": {"input_must_trigger": "r"}}], [result()], [result()])


def test_natural_lexical_fixture_has_exact_utf8_edit_contract():
    import json
    root = Path(__file__).resolve().parents[2]
    fixtures = root / "testdata/fixtures/eval"
    mapping = {
        (rule, bad): good
        for rule, bad, good in (
            line.split("\t")
            for line in (fixtures / "practical_lexical_expansion.tsv").read_text().splitlines()
            if not line.startswith("#")
        )
    }
    assert len(mapping) == 92
    records = [json.loads(line) for line in (fixtures / "practical_lexical_natural.jsonl").read_text().splitlines()]
    assert len(records) == 44
    dirty = 0
    for row in records:
        source = row["input"].encode()
        if row["input"] == row["correction"]:
            assert row["metadata"]["expected_rule_ids"] == []
            continue
        dirty += 1
        [issue] = row["metadata"]["expected_issues"]
        [rule] = issue["rule_ids_any_of"]
        [replacement] = issue["replacement_any_of"]
        start, end = issue["start"], issue["end"]
        assert mapping[rule, source[start:end].decode()] == replacement
        assert (source[:start] + replacement.encode() + source[end:]).decode() == row["correction"]
        assert row["expectations"]["input_must_trigger"] == [rule]
        assert row["expectations"]["correction_silent_rules"] == [rule]
    assert dirty == 32
