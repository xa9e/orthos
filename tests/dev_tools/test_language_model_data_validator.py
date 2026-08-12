from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.morph.validate_language_model_data import validate_all


class LanguageModelDataValidatorTest(unittest.TestCase):
    def test_builtin_language_model_data_is_valid(self):
        self.assertEqual(validate_all(Path(".")), [])

    def test_reports_seed_and_fixture_errors_together(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            grammar = root / "data" / "grammar"
            grammar.mkdir(parents=True)
            lexicon = root / "data" / "lexicon"
            lexicon.mkdir(parents=True)
            supplement_rows = []
            for number in ("sing", "plur"):
                for case in ("nom", "gen", "dat", "acc", "ins", "prep"):
                    supplement_rows.append(
                        "слово\tслово\tNOUN\t"
                        f"gender=neut|number={number}|case={case}|animacy=inan\t"
                        "project:word\tproject:paradigm:word\t"
                        "project.curated_morph_supplement"
                    )
            (lexicon / "curated_morph_supplement.tsv").write_text(
                "\n".join(supplement_rows) + "\n",
                encoding="utf-8",
            )
            (grammar / "adjective_government.seed.tsv").write_text(
                "равноценный\tdirect_object\t\tweird\tproject.test\tnote\n",
                encoding="utf-8",
            )
            (grammar / "adjective_government.fixtures.tsv").write_text(
                "другой\tdirect_object\t\tОн другой проекту.\tОн другой проектом.\tдругой проектом\n",
                encoding="utf-8",
            )
            (grammar / "distributive_periods.seed.tsv").write_text(
                "каждый\tполгода\tproject.test\tnote\n",
                encoding="utf-8",
            )
            (grammar / "partitive_quantifiers.seed.tsv").write_text(
                "большинство\tproject.test\tnote\n",
                encoding="utf-8",
            )
            (grammar / "verb_government.seed.tsv").write_text(
                "ждать\tdirect_object\t\tweird\tproject.test\tnote\n",
                encoding="utf-8",
            )
            (grammar / "verb_government.fixtures.tsv").write_text(
                "читать\tdirect_object\t\tчитать проект\tчитать проекту\tчитать проекту\n",
                encoding="utf-8",
            )
            (grammar / "verb_government.false_positive.tsv").write_text(
                "fp1\tчитать\tdirect_object\t\tчитать проекту\tчитать проекту\tMagicBoundary\treason\n",
                encoding="utf-8",
            )

            errors = validate_all(root)

        self.assertTrue(any("unknown case" in error for error in errors))
        self.assertTrue(any("has no seed row" in error for error in errors))
        self.assertTrue(any("unknown expected_blocker" in error for error in errors))


if __name__ == "__main__":
    unittest.main()
