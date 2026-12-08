#!/usr/bin/env python3
"""Verify a selected public sample group."""

import argparse
from pathlib import Path
import sys

from catalog import GROUPS, ROOT, selected, target_path, valid


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--group", action="append", choices=GROUPS)
    parser.add_argument("--data-dir", type=Path, default=ROOT / "data")
    args = parser.parse_args()
    entries = selected(ROOT / "manifest.json", args.group or ["collabscore"])
    failures = 0
    for entry in entries:
        if not valid(target_path(args.data_dir, entry), entry):
            print(f"missing or mismatched: {entry['path']}")
            failures += 1
    print(f"Checked {len(entries)} files; {failures} missing or mismatched")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
