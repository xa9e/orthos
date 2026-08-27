from pathlib import Path

from scripts.eval.audit_practical_error_maps import (
    analyze_practical_maps,
    main,
    render_human,
)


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


def test_clean_audit_allows_missing_optional_practical_dir(tmp_path: Path) -> None:
    rules_root = tmp_path / "rules"
    _write_rule(
        rules_root / "85-common-errors" / "safe.yaml",
        [("r.safe", "confusable_tokens", ["ошипка=>ошибка", "апичатка=>опечатка"])],
    )

    report = analyze_practical_maps(rules_root)

    assert report.exit_status == 0
    assert report.files_scanned == 1
    assert report.mappings_scanned == 2
    assert [(item.name, item.present) for item in report.targets] == [
        ("85-common-errors", True),
        ("86-practical-errors", False),
    ]
    assert report.file_counts[0].mappings == 2
    assert report.rule_counts == (report.rule_counts[0],)
    assert report.rule_counts[0].name == "r.safe"
    assert report.rule_counts[0].mappings == 2


def test_exact_duplicate_is_informational(tmp_path: Path) -> None:
    rules_root = tmp_path / "rules"
    _write_rule(
        rules_root / "85-common-errors" / "old.yaml",
        [("r.old", "confusable_tokens", ["ошипка=>ошибка"])],
    )
    _write_rule(
        rules_root / "86-practical-errors" / "new.yaml",
        [("r.new", "confusable_tokens", ["ошипка=>ошибка"])],
    )

    report = analyze_practical_maps(rules_root)

    assert len(report.exact_duplicates) == 1
    assert report.exact_duplicates[0].source == "ошипка"
    assert report.exact_duplicates[0].target == "ошибка"
    assert report.conflicts == ()
    assert report.exit_status == 0


def test_normalized_source_conflicting_targets_is_hard_conflict(
    tmp_path: Path, capsys
) -> None:
    rules_root = tmp_path / "rules"
    _write_rule(
        rules_root / "85-common-errors" / "old.yaml",
        [("r.old", "confusable_tokens", ["Ошибка=>исправление"])],
    )
    _write_rule(
        rules_root / "86-practical-errors" / "new.yaml",
        [("r.new", "confusable_tokens", ["ошибка=>другое"])],
    )

    report = analyze_practical_maps(rules_root)
    status = main(["--rules-root", str(rules_root)])
    capsys.readouterr()

    assert len(report.conflicts) == 1
    assert report.conflicts[0].normalized_bad == "ошибка"
    assert status == 1
    assert report.exit_status == 1


def test_case_normalized_collision_is_reported_but_informational(tmp_path: Path) -> None:
    rules_root = tmp_path / "rules"
    _write_rule(
        rules_root / "85-common-errors" / "case.yaml",
        [
            (
                "r.case",
                "case_sensitive_phrase_map",
                ["Github=>GitHub", "github=>GitHub"],
            )
        ],
    )

    report = analyze_practical_maps(rules_root)

    assert report.conflicts == ()
    assert len(report.case_collisions) == 1
    collision = report.case_collisions[0]
    assert collision.normalized_source == "github"
    assert [entry.bad for entry in collision.entries] == ["Github", "github"]
    assert report.exit_status == 0


def test_erroneous_source_equal_to_another_canonical_target_is_suspicious(
    tmp_path: Path,
) -> None:
    rules_root = tmp_path / "rules"
    _write_rule(
        rules_root / "85-common-errors" / "chain.yaml",
        [
            ("r.first", "confusable_tokens", ["ошипка=>ошибка"]),
            ("r.second", "confusable_tokens", ["ошибка=>опечатка"]),
        ],
    )

    report = analyze_practical_maps(rules_root)

    assert len(report.source_target_findings) == 1
    finding = report.source_target_findings[0]
    assert finding.normalized_value == "ошибка"
    assert finding.source_entry.rule_id == "r.second"
    assert finding.target_entry.rule_id == "r.first"
    assert report.exit_status == 4


def test_report_and_counts_are_deterministically_sorted(tmp_path: Path) -> None:
    rules_root = tmp_path / "rules"
    _write_rule(
        rules_root / "86-practical-errors" / "z.yaml",
        [("z.rule", "confusable_tokens", ["б=>бб", "а=>аа"])],
    )
    _write_rule(
        rules_root / "85-common-errors" / "a.yaml",
        [("a.rule", "confusable_tokens", ["г=>гг"])],
    )

    first = analyze_practical_maps(rules_root)
    second = analyze_practical_maps(rules_root)

    assert first == second
    assert render_human(first) == render_human(second)
    assert [item.name for item in first.file_counts] == sorted(
        item.name for item in first.file_counts
    )
    assert [item.name for item in first.rule_counts] == ["a.rule", "z.rule"]
    assert [item.name for item in first.targets] == [
        "85-common-errors",
        "86-practical-errors",
    ]
