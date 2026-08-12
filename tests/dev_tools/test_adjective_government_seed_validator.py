from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.morph.validate_adjective_government_seed import validate


class AdjectiveGovernmentSeedValidatorTest(unittest.TestCase):
    def test_builtin_seed_is_valid(self):
        self.assertEqual(validate(Path("data/grammar/adjective_government.seed.tsv")), [])

    def test_reports_unknown_case(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "seed.tsv"
            path.write_text(
                "равноценный\tdirect_object\t\tweird\tproject.test\tnote\n",
                encoding="utf-8",
            )
            errors = validate(path)
        self.assertTrue(any("unsupported case" in error for error in errors))

    def test_reports_duplicate_full_frame_key(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "seed.tsv"
            path.write_text(
                "уверенный\tprepositional_object\tв\tprep\tproject.test\tone\n"
                "уверенный\tprepositional_object\tв\tprep\tproject.test\ttwo\n",
                encoding="utf-8",
            )
            errors = validate(path)
        self.assertTrue(any("duplicate adjective-government frame" in error for error in errors))

    def test_same_lemma_may_have_distinct_frames(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "seed.tsv"
            path.write_text(
                "готовый\tprepositional_object\tк\tdat\tproject.test\tone\n"
                "готовый\tprepositional_object\tна\tacc\tproject.test\ttwo\n",
                encoding="utf-8",
            )
            self.assertEqual(validate(path), [])


if __name__ == "__main__":
    unittest.main()
