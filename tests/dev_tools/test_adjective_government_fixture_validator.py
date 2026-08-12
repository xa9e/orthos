from pathlib import Path

from scripts.morph.validate_adjective_government_fixtures import validate


ROOT = Path(__file__).resolve().parents[2]
SEED = ROOT / "data/grammar/adjective_government.seed.tsv"
FIXTURES = ROOT / "data/grammar/adjective_government.fixtures.tsv"


def test_project_adjective_government_fixtures_cover_seed() -> None:
    assert validate(SEED, FIXTURES) == []


def test_missing_fixture_is_rejected(tmp_path: Path) -> None:
    fixtures = tmp_path / "fixtures.tsv"
    fixtures.write_text(
        "# lemma\tcomplement_kind\tpreposition\tvalid_text\tinvalid_text\tinvalid_excerpt\n"
        "рад\tdirect_object\t\tОн рад встрече.\tОн рад встречу.\tрад встречу\n",
        encoding="utf-8",
    )
    errors = validate(SEED, fixtures)
    assert any("missing adjective-government fixtures" in error for error in errors)


def test_invalid_excerpt_must_match_invalid_text(tmp_path: Path) -> None:
    seed = tmp_path / "seed.tsv"
    fixtures = tmp_path / "fixtures.tsv"
    seed.write_text(
        "рад\tdirect_object\t\tdat\tproject.seed\tnote\n",
        encoding="utf-8",
    )
    fixtures.write_text(
        "рад\tdirect_object\t\tОн рад встрече.\tОн рад встречу.\tдругой фрагмент\n",
        encoding="utf-8",
    )
    errors = validate(seed, fixtures)
    assert any("is not inside invalid text" in error for error in errors)


def test_frame_key_includes_preposition(tmp_path: Path) -> None:
    seed = tmp_path / "seed.tsv"
    fixtures = tmp_path / "fixtures.tsv"
    seed.write_text(
        "уверенный\tprepositional_object\tв\tprep\tproject.seed\tnote\n",
        encoding="utf-8",
    )
    fixtures.write_text(
        "уверенный\tprepositional_object\tна\tОн уверен на проекте.\tОн уверен на проект.\tуверен на проект\n",
        encoding="utf-8",
    )
    errors = validate(seed, fixtures)
    assert any("missing adjective-government fixtures" in error for error in errors)
