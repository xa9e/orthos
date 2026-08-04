from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.morph.validate_curated_morph_supplement import validate


class CuratedMorphSupplementValidatorTest(unittest.TestCase):
    def test_builtin_supplement_is_valid(self):
        self.assertEqual(validate(Path("data/lexicon/curated_morph_supplement.tsv")), [])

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
