#!/usr/bin/env python3
"""Verify a selected public sample group."""

import argparse
import sys

from groups import arguments, prepare
from catalog import GROUPS, ROOT, selected, target_path, valid


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    data, groups = arguments(parser)
    ordinary = [group for group in groups if group in GROUPS]
    entries = selected(ROOT / "manifest.json", ordinary) if ordinary else []
    failures = 0
    for entry in entries:
        if not valid(target_path(data, entry), entry):
            print(f"missing or mismatched: {entry['path']}")
            failures += 1
    if ordinary:
        print(f"Checked {len(entries)} files; {failures} missing or mismatched")
    prepare(groups, data)
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
