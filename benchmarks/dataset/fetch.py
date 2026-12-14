#!/usr/bin/env python3
"""Download pinned sample groups without replacing existing files."""

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import os
from pathlib import Path
import tempfile
import urllib.request
import subprocess
import sys

from catalog import GROUPS, ROOT, selected, target_path, valid


def fetch(entry, root):
    target = target_path(root, entry)
    if target.exists():
        if valid(target, entry):
            return f"verified {entry['path']}"
        raise ValueError(f"existing file has unexpected content: {target}")
    target.parent.mkdir(parents=True, exist_ok=True)
    request = urllib.request.Request(entry["url"], headers={"User-Agent": "Ossia sample fetcher"})
    source = urllib.request.urlopen(request, timeout=60)
    temp = None
    try:
        with source as response, tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as output:
            temp = Path(output.name)
            sha = hashlib.sha256()
            size = 0
            while chunk := response.read(1024 * 1024):
                size += len(chunk)
                if size > entry["bytes"]:
                    raise ValueError(f"download exceeds expected size: {entry['path']}")
                sha.update(chunk)
                output.write(chunk)
        if size != entry["bytes"] or sha.hexdigest() != entry["sha256"]:
            raise ValueError(f"download size or SHA-256 mismatch: {entry['path']} "
                             f"(expected {entry['bytes']} bytes / {entry['sha256']}, "
                             f"received {size} bytes / {sha.hexdigest()})")
        try:
            os.link(temp, target)
        except FileExistsError:
            if not valid(target, entry):
                raise ValueError(f"existing file has unexpected content: {target}")
        return f"downloaded {entry['path']}"
    finally:
        if temp is not None:
            temp.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--group", action="append", choices=(*GROUPS, "debussy", "kraisler", "groove"))
    parser.add_argument("--data-dir", type=Path, default=ROOT / "data")
    args = parser.parse_args()
    groups = args.group or ["collabscore"]
    ordinary = [group for group in groups if group in GROUPS]
    entries = selected(ROOT / "manifest.json", ordinary) if ordinary else []
    errors = []
    with ThreadPoolExecutor(max_workers=4) as pool:
        futures = {pool.submit(fetch, entry, args.data_dir): entry for entry in entries}
        for future in as_completed(futures):
            try:
                print(future.result(), flush=True)
            except Exception as error:
                errors.append(f"{futures[future]['path']}: {error}")
    if errors:
        raise SystemExit("\n".join(errors))
    if "debussy" in groups:
        subprocess.run([sys.executable, str(Path(__file__).with_name("fetch_debussy.py")),
                        "--output", str(args.data_dir / "benchmark/debussy")], check=True)
    for group in ("kraisler", "groove"):
        if group not in groups:
            continue
        subprocess.run([sys.executable, str(Path(__file__).with_name("fetch_kraisler.py")), "--group", group, "--data-dir", str(args.data_dir)], check=True)
    if ordinary:
        print(f"Ready: {len(entries)} files")


if __name__ == "__main__":
    main()
