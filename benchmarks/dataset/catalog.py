"""Shared sample catalog selection and integrity checks."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
GROUPS = ("collabscore", "musicocr", "urmp", "pianovam")


def selected(manifest, groups):
    catalog = json.loads(manifest.read_text())
    if catalog.get("version") != 2:
        raise ValueError("unsupported sample catalog version")
    entries = [entry for entry in catalog["files"] if entry["group"] in groups]
    if {entry["group"] for entry in entries} != set(groups):
        raise ValueError("sample group missing from catalog")
    return entries


def target_path(root, entry):
    root = root.resolve()
    target = (root / entry["path"]).resolve()
    if not target.is_relative_to(root) or target == root:
        raise ValueError(f"sample path escapes data directory: {entry['path']}")
    return target


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1024 * 1024), b""):
            sha.update(chunk)
    return sha.hexdigest()


def valid(path, entry):
    return path.is_file() and path.stat().st_size == entry["bytes"] and digest(path) == entry["sha256"]
