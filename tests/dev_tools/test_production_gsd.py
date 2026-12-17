import pytest

from scripts.eval import production_gsd as gsd


def test_mutation_uses_annotation_not_just_word_suffix():
    rows = {
        "1": ["1", "отправлено", "отправить", "VERB", "_",
              "VerbForm=Part|Variant=Short|Voice=Pass", "0", "root"],
        "2": ["2", "письмо", "письмо", "NOUN", "_", "Gender=Neut|Number=Sing", "1", "nsubj:pass"],
        "3": ["3", "которое", "который", "PRON", "_", "Gender=Neut|Number=Sing|Case=Nom", "4", "nsubj"],
        "4": ["4", "пришло", "прийти", "VERB", "_", "VerbForm=Fin", "2", "acl:relcl"],
        "5": ["5", "рано", "рано", "ADV", "_", "_", "4", "advmod"],
    }
    assert list(gsd.mutations(rows)) == [("1", "passive_nn", "отправленно"),
                                         ("3", "relative_subject", "который")]
    rows["1"][5] = "VerbForm=Fin"
    rows["2"][5] = "Number=Plur"
    assert list(gsd.mutations(rows)) == []


def test_preposition_must_be_attached_to_relative():
    rows = {
        "1": ["1", "парк", "парк", "NOUN", "_", "Gender=Masc|Number=Sing", "0", "root"],
        "2": ["2", "в", "в", "ADP", "_", "_", "3", "case"],
        "3": ["3", "котором", "который", "PRON", "_", "Gender=Masc|Number=Sing|Case=Loc", "4", "obl"],
        "4": ["4", "живут", "жить", "VERB", "_", "VerbForm=Fin", "1", "acl:relcl"],
    }
    assert list(gsd.mutations(rows)) == [("3", "relative_preposition", "которому")]
    rows["2"][6] = "4"
    assert list(gsd.mutations(rows)) == []


def test_gsd_is_optional_and_file_digest_is_mandatory(tmp_path):
    fake = tmp_path / "test.conllu"
    fake.write_text("unverified", encoding="utf-8")
    with pytest.raises(ValueError, match="pinned"):
        gsd.load_cases(fake)
