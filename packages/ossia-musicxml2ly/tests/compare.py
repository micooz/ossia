#!/usr/bin/env python3
"""Compare two standalone converters on every pinned corpus input."""

import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from run import CASE_COUNT, SUFFIXES, check_corpus, unpack


def convert(binary, source, directory, ignore_page_layout):
    directory.mkdir()
    input_file = directory / "input.musicxml"
    input_file.write_bytes(source.read_bytes())
    output = directory / "converted.ly"
    result = subprocess.run(
        [binary, input_file, output, *(["--ignore-page-layout"] if ignore_page_layout else [])],
        cwd=directory, capture_output=True, timeout=60,
    )
    if result.returncode == 0 and (not output.is_file() or not output.stat().st_size):
        raise ValueError(f"{binary}: succeeded without nonempty output for {source}")
    if result.returncode < 0:
        raise RuntimeError(f"{binary}: terminated by signal {-result.returncode} for {source}")
    return result.returncode, output.read_bytes() if output.is_file() else None, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--corpus", type=Path, default=Path(__file__).resolve().parent / "corpus")
    parser.add_argument("--ignore-page-layout", action="store_true")
    args = parser.parse_args()
    reference = args.reference.resolve(strict=True)
    candidate = args.candidate.resolve(strict=True)
    corpus = args.corpus.resolve(strict=True)
    check_corpus(corpus)
    inputs = sorted(p for p in (corpus / "xmlFiles").rglob("*") if p.is_file() and p.suffix.lower() in SUFFIXES)
    if len(inputs) != CASE_COUNT or len({p.name for p in inputs}) != CASE_COUNT:
        raise ValueError(f"expected {CASE_COUNT} inputs with distinct names")
    differences = []
    successes = 0
    for path in inputs:
        with TemporaryDirectory(prefix="ossia-musicxml-diff-") as temp:
            work = Path(temp)
            source = unpack(path, work)
            old = convert(reference, source, work / "reference", args.ignore_page_layout)
            new = convert(candidate, source, work / "candidate", args.ignore_page_layout)
            if old[0] != new[0] or (old[0] == 0 and old[1] != new[1]) or (old[0] != 0 and old[2] != new[2]):
                differences.append(path.name)
                print(f"Different: {path.name} (exit {old[0]} -> {new[0]})", flush=True)
            if old[0] == 0:
                successes += 1
    print(f"{len(inputs)} cases compared; {successes} reference conversions; {len(differences)} differences")
    return int(bool(differences))


if __name__ == "__main__":
    raise SystemExit(main())
