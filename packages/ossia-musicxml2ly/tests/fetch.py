#!/usr/bin/env python3
"""Fetch the pinned MusicXML test suite into this package."""

import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from run import CORPUS_REV, check_corpus

CORPUS = Path(__file__).resolve().parent / "corpus"
URL = "https://github.com/w3c-cg/musicxmlTestSuite.git"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", action="store_true", help="check the local checkout without downloading")
    args = parser.parse_args()
    if args.verify or CORPUS.exists():
        check_corpus(CORPUS)
        print(f"Corpus already available: {CORPUS}")
        return
    with TemporaryDirectory(prefix=".musicxml-fetch-", dir=CORPUS.parent) as temp:
        checkout = Path(temp) / "checkout"
        subprocess.run(["git", "clone", "--no-checkout", URL, checkout], check=True)
        subprocess.run(["git", "-C", checkout, "checkout", "--detach", CORPUS_REV], check=True)
        check_corpus(checkout)
        checkout.rename(CORPUS)
    print(f"Corpus available: {CORPUS}")


if __name__ == "__main__":
    main()
