from pathlib import Path

from scripts.eval.check_replacement_map_conflicts import analyze_rules, render_human


def _write_rule(path: Path, rules: list[tuple[str, str, list[str]]]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    chunks = ["version: 1", "rules:"]
    for rule_id, kind, forms in rules:
        chunks.extend(
            [
                f"- id: {rule_id}",
                "  detector:",
                f"    kind: {kind}",
                "    forms:",
                *[f"    - {form}" for form in forms],
                "    message: test",
            ]
        )
    path.write_text("\n".join(chunks) + "\n", encoding="utf-8")


def test_no_conflict(tmp_path: Path) -> None:
    _write_rule(
        tmp_path / "rules" / "nested" / "safe.yaml",
        [
            ("r.one", "confusable_tokens", ["ошипка=>ошибка"]),
            ("r.two", "confusable_tokens", ["апичатка=>опечатка"]),
        ],
    )

    report = analyze_rules(tmp_path / "rules")

    assert report.conflicts == ()
    assert report.duplicates == ()
    assert report.malformed == ()
    assert report.exit_status == 0


def test_exact_duplicate_is_informational_across_rule_ids(tmp_path: Path) -> None:
    _write_rule(
        tmp_path / "rules" / "duplicates.yaml",
        [
            ("r.lower", "confusable_tokens", ["ошибка=>исправление"]),
            ("r.upper", "confusable_tokens", ["ОШИБКА=>исправление"]),
        ],
    )

    report = analyze_rules(tmp_path / "rules")

    assert report.conflicts == ()
    assert len(report.duplicates) == 1
    assert report.duplicates[0].normalized_bad == "ошибка"
    assert {report.duplicates[0].left.rule_id, report.duplicates[0].right.rule_id} == {
        "r.lower",
        "r.upper",
    }
    assert report.exit_status == 0


def test_conflicting_replacement_is_hard_conflict(tmp_path: Path) -> None:
    _write_rule(
        tmp_path / "rules" / "conflict.yaml",
        [
            ("r.one", "confusable_tokens", ["Ошибка=>исправление"]),
            ("r.two", "confusable_tokens", ["ошибка=>другое"]),
        ],
    )

    report = analyze_rules(tmp_path / "rules")

    assert len(report.conflicts) == 1
    finding = report.conflicts[0]
    assert finding.normalized_bad == "ошибка"
    assert {finding.left.replacement, finding.right.replacement} == {"исправление", "другое"}
    assert report.exit_status == 1


def test_phrase_map_conflict_uses_case_insensitive_bad_form(tmp_path: Path) -> None:
    _write_rule(
        tmp_path / "rules" / "phrases.yaml",
        [
            ("r.one", "phrase_map", ["По приезду=>по приезде"]),
            ("r.two", "phrase_map", ["по приезду=>после приезда"]),
        ],
    )

    report = analyze_rules(tmp_path / "rules")

    assert len(report.conflicts) == 1
    assert report.conflicts[0].normalized_bad == "по приезду"
    assert report.conflicts[0].detector_kind == "phrase_map"


def test_case_sensitive_bad_forms_remain_distinct(tmp_path: Path) -> None:
    _write_rule(
        tmp_path / "rules" / "case.yaml",
        [
            ("r.title", "case_sensitive_phrase_map", ["Github=>GitHub"]),
            ("r.lower", "case_sensitive_phrase_map", ["github=>github.example"]),
        ],
    )

    report = analyze_rules(tmp_path / "rules")

    assert report.conflicts == ()
    assert report.duplicates == ()
    assert report.exit_status == 0


def test_malformed_mapping_is_reported_without_crashing(tmp_path: Path) -> None:
    _write_rule(
        tmp_path / "rules" / "bad.yaml",
        [
            (
                "r.bad",
                "confusable_tokens",
                ["missing separator", "=>missing bad", "missing good=>", "valid=>ok"],
            )
        ],
    )

    report = analyze_rules(tmp_path / "rules")

    assert report.mappings_scanned == 1
    assert len(report.malformed) == 3
    assert {problem.reason for problem in report.malformed} == {
        "missing '=>' separator",
        "empty bad form",
        "empty replacement",
    }
    assert report.exit_status == 2
    assert "MALFORMED (3)" in render_human(report)


def test_findings_are_deterministically_ordered(tmp_path: Path) -> None:
    _write_rule(
        tmp_path / "rules" / "z.yaml",
        [
            ("z.two", "confusable_tokens", ["б=>два", "а=>два"]),
            ("z.one", "confusable_tokens", ["б=>один", "а=>один"]),
        ],
    )

    first = analyze_rules(tmp_path / "rules")
    second = analyze_rules(tmp_path / "rules")

    assert first == second
    assert [finding.normalized_bad for finding in first.conflicts] == ["а", "б"]


def test_json_cli_is_machine_readable_and_uses_bitmask_exit(tmp_path: Path, capsys) -> None:
    import json

    from scripts.eval.check_replacement_map_conflicts import main

    _write_rule(
        tmp_path / "rules" / "mixed.yaml",
        [
            ("r.one", "confusable_tokens", ["форма=>один", "broken"]),
            ("r.two", "confusable_tokens", ["ФОРМА=>два"]),
        ],
    )

    status = main(["--rules-root", str(tmp_path / "rules"), "--json"])
    payload = json.loads(capsys.readouterr().out)

    assert status == 3
    assert payload["summary"] == {
        "conflicts": 1,
        "duplicates": 0,
        "malformed": 1,
        "exit_status": 3,
    }


def test_missing_rules_root_is_not_silent_success(tmp_path: Path) -> None:
    report = analyze_rules(tmp_path / "missing-rules")

    assert report.files_scanned == 0
    assert report.mappings_scanned == 0
    assert len(report.malformed) == 1
    assert report.malformed[0].detector_kind == "<root>"
    assert report.exit_status == 2
