from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.morph.validate_curated_morph_supplement import validate


class CuratedMorphSupplementValidatorTest(unittest.TestCase):
    def test_builtin_supplement_is_valid(self):
        self.assertEqual(validate(Path("data/lexicon/curated_morph_supplement.tsv")), [])


    def test_accepts_typed_pronoun_supplement_row(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "supplement.tsv"
            path.write_text(
                "я\tя\tNPRO\tnumber=sing|case=nom|person=1\tproject:ya\tproject:paradigm:ya\tproject.curated_morph_supplement\n",
                encoding="utf-8",
            )
            self.assertEqual(validate(path), [])

    def test_rejects_incomplete_paradigm(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "supplement.tsv"
            path.write_text(
                "слово\tслово\tNOUN\tgender=neut|number=sing|case=nom|animacy=inan\tproject:word\tproject:paradigm:word\tproject.curated_morph_supplement\n",
                encoding="utf-8",
            )
            errors = validate(path)
        self.assertTrue(any("missing signatures" in error for error in errors))


if __name__ == "__main__":
    unittest.main()


def test_accepts_non_noun_paradigms_and_featureless_adverb(tmp_path: Path) -> None:
    path = tmp_path / "supplement.tsv"
    rows = [
        "должен\tдолжный\tADJ\tgender=masc|number=sing|adj_form=short\tid:a\tpar:a\tproject.curated_morph_supplement",
        "должна\tдолжный\tADJ\tgender=fem|number=sing|adj_form=short\tid:a\tpar:a\tproject.curated_morph_supplement",
        "должно\tдолжный\tADJ\tgender=neut|number=sing|adj_form=short\tid:a\tpar:a\tproject.curated_morph_supplement",
        "должны\tдолжный\tADJ\tnumber=plur|adj_form=short\tid:a\tpar:a\tproject.curated_morph_supplement",
        "детерминированно\tдетерминированно\tADV\t\tid:adv\tpar:adv\tproject.curated_morph_supplement",
    ]
    path.write_text("\n".join(rows) + "\n", encoding="utf-8")
    assert validate(path) == []


def test_rejects_incomplete_short_form_paradigm(tmp_path: Path) -> None:
    path = tmp_path / "supplement.tsv"
    path.write_text(
        "должен\tдолжный\tADJ\tgender=masc|number=sing|adj_form=short\tid:a\tpar:a\tproject.curated_morph_supplement\n",
        encoding="utf-8",
    )
    errors = validate(path)
    assert any("missing signatures for ADJ agreement" in error for error in errors)
