from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.morph.validate_adjective_government_seed import validate


class AdjectiveGovernmentSeedValidatorTest(unittest.TestCase):
    def test_builtin_seed_is_valid(self):
        self.assertEqual(validate(Path("data/grammar/adjective_government.seed.tsv")), [])

    def test_rejects_unknown_case_and_duplicate_lemma(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "seed.tsv"
            path.write_text(
                "равноценный\tweird\tproject.test\tnote\n"
                "равноценный\tdat\tproject.test\tnote\n",
                encoding="utf-8",
            )
            errors = validate(path)
        self.assertTrue(any("unknown case" in error for error in errors))
        self.assertTrue(any("duplicate" in error for error in errors))


if __name__ == "__main__":
    unittest.main()
