from __future__ import annotations

import unittest

from tests.importer_tests.benchmark_orchestration import BenchmarkOrchestrationTests
from tests.importer_tests.benchmark_smoke import ImporterBenchmarkSmokeTests
from tests.importer_tests.technical_prose import TechnicalProseImporterTests
from tests.importer_tests.technical_error_injection import TechnicalErrorInjectionTests
from tests.importer_tests.generic_pair_smoke import GenericPairImporterSmokeTests
from tests.importer_tests.importer_smoke import ImporterSmokeTests
from tests.importer_tests.morph_importer_smoke import MorphImporterSmokeTests

__all__ = [
    "BenchmarkOrchestrationTests",
    "ImporterBenchmarkSmokeTests",
    "TechnicalProseImporterTests",
    "TechnicalErrorInjectionTests",
    "GenericPairImporterSmokeTests",
    "ImporterSmokeTests",
    "MorphImporterSmokeTests",
]


if __name__ == "__main__":
    unittest.main()
