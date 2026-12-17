#!/usr/bin/env python3
"""Build one offline Android import from an installed, unmodified morph-cache-v2."""
import argparse
import hashlib
from pathlib import Path
import zipfile

# Pin the uncompressed official assets, not the user's (possibly rebuilt) indexes.
# Keep in sync with MorphPack.java. The ZIP itself is not the trust anchor.
FILES = {
    "opencorpora.bincache": "9e51e56ab3b8dd9bef5119a744aafaf57b3facab09dd27107863fb372563cf36",
    "opencorpora.bincache.idx": "b2e73a2feb962c024d0e29ef39511aca723d238d0dbc0a1c9455dadd769f094b",
    "opencorpora.bincache.lidx": "6566fe2e73eb01204f99b8f664876a3f6aab99752e41b3a039b47f1bd318a1ef",
}


def pack(source, destination):
    with destination.open("xb") as output:
        try:
            with zipfile.ZipFile(output, "w", allowZip64=False) as archive:
                for name, expected in FILES.items():
                    sha = hashlib.sha256()
                    entry = zipfile.ZipInfo(name)
                    entry.compress_type = zipfile.ZIP_DEFLATED
                    with (source / name).open("rb") as data, archive.open(entry, "w") as sink:
                        while chunk := data.read(256 * 1024):
                            sha.update(chunk)
                            sink.write(chunk)
                    if sha.hexdigest() != expected:
                        raise ValueError(f"{name} is not the official morph-cache-v2. "
                                         "Use orthos morph-install --dest NEW_DIRECTORY")
                notice = Path(__file__).with_name("OpenCorpora.txt").read_bytes()
                archive.writestr(zipfile.ZipInfo("OpenCorpora.txt"), notice)
            output.flush()
        except BaseException:
            # Only the new, exclusive file created by this call can be removed.
            destination.unlink()
            raise
    print(f"{destination}: {destination.stat().st_size:,} bytes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="directory from orthos morph-install --dest")
    parser.add_argument("destination", type=Path, help="new orthos-opencorpora-v2.zip")
    args = parser.parse_args()
    try:
        pack(args.source, args.destination)
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")
