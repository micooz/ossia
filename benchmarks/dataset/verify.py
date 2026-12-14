#!/usr/bin/env python3
"""Verify a selected public sample group."""

import argparse
from pathlib import Path
import sys
import subprocess

from catalog import GROUPS, ROOT, selected, target_path, valid


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--group", action="append", choices=(*GROUPS, "debussy", "kraisler", "groove"))
    parser.add_argument("--data-dir", type=Path, default=ROOT / "data")
    args = parser.parse_args()
    groups = args.group or ["collabscore"]
    ordinary = [group for group in groups if group in GROUPS]
    entries = selected(ROOT / "manifest.json", ordinary) if ordinary else []
    failures = 0
    for entry in entries:
        if not valid(target_path(args.data_dir, entry), entry):
            print(f"missing or mismatched: {entry['path']}")
            failures += 1
    if ordinary:
        print(f"Checked {len(entries)} files; {failures} missing or mismatched")
    if "debussy" in groups:
        result = subprocess.run([sys.executable, str(Path(__file__).with_name("fetch_debussy.py")),
                                 "--output", str(args.data_dir / "benchmark/debussy"), "--verify"])
        failures += result.returncode != 0
    for group in ("kraisler", "groove"):
        if group not in groups:
            continue
        result = subprocess.run([sys.executable, str(Path(__file__).with_name("fetch_kraisler.py")), "--group", group,
                                 "--data-dir", str(args.data_dir), "--verify"])
        failures += result.returncode != 0
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
