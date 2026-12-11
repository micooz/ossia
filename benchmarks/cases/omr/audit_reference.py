"""Verify the pinned OMR reference files and their page-to-score alignment."""

import argparse
import json
import platform
import tempfile
from pathlib import Path
import xml.etree.ElementTree as ET

import PIL
from PIL import Image

from derive import derive
from score import page_numbers



def validate_reference(root, numbers, case_id):
    parts = root.findall("part")
    if not parts:
        raise ValueError(f"{case_id}: reference has no parts")
    for part in parts:
        measures = [measure.get("number") for measure in part.findall("measure")]
        if len(set(measures)) != len(measures) or measures[:len(numbers)] != numbers:
            raise ValueError(f"{case_id}: page is not a unique contiguous prefix in every part")
    return len(parts)


def audit_case(case, data, catalog):
    from run import digest, inputs

    files = inputs(case, data, catalog)
    numbers = page_numbers(files["annotations.json"], files["mei"])
    root = ET.parse(files["musicxml"]).getroot()
    part_count = validate_reference(root, numbers, case["id"])
    with Image.open(files["jpg"]) as image:
        dimensions = list(image.size)
    with tempfile.TemporaryDirectory(prefix="ossia-omr-reference-") as directory:
        derived = derive(files["jpg"], "resize-2x", Path(directory))
        derived_hash = digest(derived)
    return {"id": case["id"], "split": case["split"], "input_sha256": {k: digest(v) for k, v in files.items()},
            "dimensions": dimensions, "resize_2x_sha256": derived_hash,
            "reference_measure_numbers": numbers, "reference_parts": part_count}


def main():
    from run import CASES, digest

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, default=Path("benchmarks/dataset/data"))
    parser.add_argument("--catalog", type=Path, default=Path("benchmarks/dataset/manifest.json"))
    args = parser.parse_args()
    config = json.loads(CASES.read_text())
    if digest(args.catalog) != config["dataset_manifest_sha256"]:
        raise ValueError("sample catalog SHA-256 differs from pinned case manifest")
    catalog = {entry["path"]: entry for entry in json.loads(args.catalog.read_text())["files"]}
    report = {"case_manifest_sha256": digest(CASES), "catalog_sha256": digest(args.catalog),
              "audit_sha256": digest(Path(__file__)), "derive_sha256": digest(Path(__file__).with_name("derive.py")),
              "python": platform.python_version(), "pillow": PIL.__version__,
              "scope": "File integrity and page-to-reference measure structure; not musical correctness",
              "cases": [audit_case(case, args.data, catalog) for case in config["cases"]]}
    print(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
