"""Validate the public link gate without requiring a local Android SDK."""

import runpy
import unittest
from pathlib import Path


VERIFY = Path(__file__).resolve().parents[1] / "integrations/android/verify-apk.py"
require_public_links = runpy.run_path(str(VERIFY))["require_public_links"]
PUBLIC = """    resource 0x7f080016 string/dictionary_download_url
      () ""
    resource 0x7f080023 string/dictionary_release_url
      () "https://github.com/xa9e/orthos/releases/tag/morph-cache-v2"
    resource 0x7f080024 string/dictionary_space
      () "Размер словаря"
"""


class PublicReleaseTests(unittest.TestCase):
    def test_default_compiled_links(self):
        require_public_links(PUBLIC)

    def test_reject_overrides_aliases_and_missing_resources_without_echoing_the_url(self):
        for bad in (
            PUBLIC.replace('() ""', '() "https://example.org/private"'),
            PUBLIC.replace('() ""', '() ""\n      (ru) "https://example.org/private"'),
            PUBLIC.replace("morph-cache-v2", "morph-cache-v2?private"),
            PUBLIC.replace('() ""', '() @string/private'),
            PUBLIC.replace("dictionary_download_url", "missing"),
            PUBLIC + PUBLIC,
        ):
            with self.assertRaises(SystemExit) as error:
                require_public_links(bad)
            self.assertNotIn("private", str(error.exception))
