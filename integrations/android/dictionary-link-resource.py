#!/usr/bin/env python3
"""Stage an optional HTTPS dictionary link, without changing tracked resources."""

import os
from pathlib import Path
import re
import shutil
import sys
from urllib.parse import urlsplit
from xml.etree import ElementTree as ET


def resources(source, destination):
    url = os.environ.get("ORTHOS_ANDROID_DICTIONARY_URL", "")
    if not url:
        return source
    try:
        # No whitespace, embedded credentials, URI escapes via backslash,
        # markup, or non-HTTPS handlers. Percent-encoded path/query are fine.
        if not re.fullmatch(r"https://[A-Za-z0-9._~:/?#\[\]@!$&()*+,;=%-]+", url):
            raise ValueError
        parsed = urlsplit(url)
        if not parsed.hostname or parsed.username is not None or parsed.password is not None:
            raise ValueError
        if parsed.port == 0:
            raise ValueError
    except ValueError:
        # Do not reveal a private build's link in logs even on a typo.
        raise SystemExit("ORTHOS_ANDROID_DICTIONARY_URL must be an absolute HTTPS URL without credentials.") from None
    shutil.copytree(source, destination)
    xml = ET.Element("resources")
    ET.SubElement(xml, "string", name="dictionary_download_url",
                  translatable="false", formatted="false").text = url
    ET.ElementTree(xml).write(destination / "values/dictionary_link.xml",
                              encoding="utf-8", xml_declaration=True)
    return destination


if __name__ == "__main__":
    print(resources(*map(Path, sys.argv[1:])))
