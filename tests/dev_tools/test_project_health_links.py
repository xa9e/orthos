from pathlib import Path

from scripts.dev.project_health_links import relative_markdown_link_errors


def test_relative_markdown_links_accept_existing_paths_and_skip_external(tmp_path: Path) -> None:
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs" / "guide.md").write_text("guide\n")
    (tmp_path / "README.md").write_text(
        "[guide](docs/guide.md#section)\n"
        "[web](https://example.com/missing)\n"
        "```md\n[example](does-not-exist.md)\n```\n"
    )
    assert relative_markdown_link_errors(tmp_path, {"target"}) == []


def test_relative_markdown_links_report_missing_path_with_line(tmp_path: Path) -> None:
    (tmp_path / "README.md").write_text("intro\n[missing](docs/missing.md)\n")
    assert relative_markdown_link_errors(tmp_path, set()) == [
        "README.md:2: broken relative Markdown link `docs/missing.md`"
    ]


def test_relative_markdown_links_ignore_generated_trees(tmp_path: Path) -> None:
    target = tmp_path / "target"
    target.mkdir()
    (target / "README.md").write_text("[missing](nope.md)\n")
    assert relative_markdown_link_errors(tmp_path, {"target"}) == []
