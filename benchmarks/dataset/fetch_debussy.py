"""Fetch pinned development pages and record their uncertain model overlap."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import urllib.request
import xml.etree.ElementTree as ET

from validate import validate


REVISION = "7466316bedd45a3b65cd022b81d4c9b85df22063"
API = "https://datasets-server.huggingface.co/rows?dataset=HugoSchtr%2Fdebussy-omr-fullpage-lvl&config=default&split=test&offset=0&length=5"
EXPECTED = {
    "12148_btv1b10073993b_f2": ("6cf197c7234c2dffda7de961f78cc280432961f7caa70fac1ba4154df5d7f181", "6e86365425fe7597da8bed2432c892594d2c69898ebbee126884ae5e57a51d7d"),
    "12148_btv1b10073993b_f4": ("21a4aee0846c17f835e41f3cc87f101dbb232e75c80a948e2a80fbeb2bd60e7f", "5b9a713cb742006a916ef2982e4eac8728c5c4bb7c26ad6ca81bd37ede48637f"),
    "12148_btv1b10073993b_f5": ("5c80f2d1cbd18a618fe8e54e1a0d9b05b4409b3054220072593c6b4928a03180", "dde30073d4ba4fdf11ac1e12b9d09a49f8ebb24ee27f1e89ea9779586e44ee9e"),
    "12148_btv1b100758011_f10": ("1c3df4b114cf96e5366af95bc42290c8642e0aff06f3fbff8f43342ab2a697d2", "35a802e4d36d180fbc25a03910753a0471fbc778ebccaf2a484b973fd2423edc"),
    "12148_btv1b100758011_f21": ("cda15433c33ad11ec6e20282696d0de8360864c86142a14e7901ca04f024b4c7", "57a46936c8de5c3006b954b32764749d8a92f3bcf49fc032522f75ecf7530f2c"),
}


def fetch(url):
    with urllib.request.urlopen(url, timeout=120) as response:
        return response.read()


def store(path, data, expected):
    actual = hashlib.sha256(data).hexdigest()
    if actual != expected:
        raise ValueError(f"unexpected hash for {path}: {actual}")
    if path.exists() and path.read_bytes() != data:
        raise ValueError(f"refusing to overwrite {path}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return {"path": path.as_posix(), "sha256": actual}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--verify", action="store_true", help="verify pinned local files without network access")
    parser.add_argument("--cases-dir", type=Path, default=Path(__file__).resolve().parent.parent / "cases/generated/debussy")
    args = parser.parse_args()
    root = args.output.resolve()
    if args.verify:
        for name, (image_sha, xml_sha) in EXPECTED.items():
            for filename, expected in (("page.jpg", image_sha), ("score.musicxml", xml_sha)):
                path = root / name / filename
                if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
                    raise ValueError(f"missing or mismatched file: {path}")
        validate(json.loads((root / "manifest.json").read_text()), root)
        catalog = (root / "omr-catalog.json").read_bytes()
        cases = json.loads((args.cases_dir / "omr-cases.json").read_text())
        if hashlib.sha256(catalog).hexdigest() != cases["dataset_manifest_sha256"]:
            raise ValueError("Debussy OMR catalog mismatch")
        print(f"Verified {len(EXPECTED)} Debussy pages")
        return
    root.mkdir(parents=True, exist_ok=True)
    rows = json.loads(fetch(API))["rows"]
    cases, catalog, omr = [], [], []
    if {item["row"]["filename"] for item in rows} != set(EXPECTED):
        raise ValueError("dataset API returned unexpected row identities")
    for item in rows:
        row = item["row"]
        name = row["filename"]
        image_url = row["image"]["src"]
        if f"/{REVISION}/" not in image_url:
            raise ValueError(f"unexpected image revision for {name}")
        image = fetch(image_url)
        xml = row["musicxml"].encode("utf-8")
        image_path = root / name / "page.jpg"
        xml_path = root / name / "score.musicxml"
        entries = []
        for path, data, expected in ((image_path, image, EXPECTED[name][0]), (xml_path, xml, EXPECTED[name][1])):
            entry = store(path, data, expected)
            entry["path"] = path.relative_to(root).as_posix()
            entries.append(entry)
            catalog.append({**entry, "bytes": len(data)})
        parsed = ET.fromstring(xml)
        parts = [[measure.get("number") for measure in part.findall("measure")] for part in parsed.findall("part")]
        compatible = bool(parts and parts[0] and all(p == parts[0] for p in parts)
                          and len(set(parts[0])) == len(parts[0]) and all(parts[0]))
        cases.append({"id": name, "kind": "real", "split": "development", "source_groups": [row["document_id"]],
                      "source": {"url": "https://huggingface.co/datasets/HugoSchtr/debussy-omr-fullpage-lvl",
                                 "license": "CC BY 4.0; verify BnF source conditions", "first_publication": None,
                                 "revision": REVISION, "dataset_release_evidence": "https://huggingface.co/api/datasets/HugoSchtr/debussy-omr-fullpage-lvl/tree/7466316bedd45a3b65cd022b81d4c9b85df22063/data?expand=true"},
                      "models": [{"model": "copisteria", "version": "935a273ac188f733af745639a741adaaa180b118", "checked_on": "2026-12-11", "overlap": "unknown",
                                  "evidence": "https://github.com/kobimusic/copisteria", "weight_sha256": {"copista-28m-trunk.onnx": "28a60e3d85b15679ebc2cbd854db289a5525887ad2e843ed52f1cd624f238f92", "copista-28m-verifier.onnx": "ead2cc870293504ebd2a3de9ba64b598b285306cae6fae84163c60a71d4d6ba5", "copista-evidence.onnx": "37257aacbfab45243fe47fd24d22cee4d0e24e69c78e06e2736fb9e55fcac847"}},
                                 {"model": "homr", "version": "509-v1", "checked_on": "2026-12-11", "overlap": "unknown",
                                  "evidence": "https://github.com/liebharc/homr/blob/main/Training.md", "weight_sha256": {"decoder": "99a6ac39770616bc1a20d6c409bb85fbbe21ba47f972984f9ef834fb5741b96f", "encoder": "ee5767286c60dc3d567fe72b6560e7285261ede1535b4215153c199ab3057559", "segnet": "6ed36640db4ef5d223098b6d5efe4eda97c66b24a2c72faab8a018c749003a8d"}}],
                      "reference_status": "upstream reference; not manually verified", "files": {"image": entries[0], "musicxml": entries[1]},
                      "omr_measure_mapping": "available" if compatible else "unavailable"})
        if compatible:
            omr.append({"id": name, "split": "development", "measure_numbers": parts[0],
                        "files": {"jpg": entries[0]["path"], "musicxml": entries[1]["path"]}})
    manifest = {"version": 1, "cases": cases}
    validate(manifest, root)
    (root / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    catalog_path = root / "omr-catalog.json"
    catalog_path.write_text(json.dumps({"version": 1, "files": catalog}, indent=2) + "\n")
    cases_dir = args.cases_dir
    cases_dir.mkdir(parents=True, exist_ok=True)
    omr_manifest = {"version": 1, "dataset_manifest": os.path.relpath(catalog_path, cases_dir),
                    "dataset_manifest_sha256": hashlib.sha256(catalog_path.read_bytes()).hexdigest(),
                    "group": "debussy-handwritten-exploratory", "cases": omr}
    (cases_dir / "omr-cases.json").write_text(json.dumps(omr_manifest, indent=2) + "\n")
    print(f"Fetched {len(cases)} pages from {len(set(c['source_groups'][0] for c in cases))} manuscripts; {len(omr)} structurally eligible for OMR")


if __name__ == "__main__":
    main()
