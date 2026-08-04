from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.morph.validate_distributive_periods_seed import validate


class DistributivePeriodsSeedValidatorTest(unittest.TestCase):
    def test_builtin_seed_is_valid(self):
        self.assertEqual(validate(Path("data/grammar/distributive_periods.seed.tsv")), [])

    def test_rejects_duplicate_pair(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "seed.tsv"
            path.write_text(
                "каждый\tполгода\tproject.test\tnote\n"
                "каждый\tполгода\tproject.test\tnote\n",
                encoding="utf-8",
            )
            errors = validate(path)
        self.assertTrue(any("duplicate" in error for error in errors))


if __name__ == "__main__":
    unittest.main()
