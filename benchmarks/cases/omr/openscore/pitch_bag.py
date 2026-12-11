"""Compare written-pitch multisets without assuming a part or measure layout."""

import argparse
from collections import Counter
from fractions import Fraction
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pitches(path):
    root = ET.parse(path).getroot()
    if root.tag != "score-partwise":
        raise ValueError("expected partwise MusicXML")
    notes = Counter()
    for pitch in root.findall("./part/measure/note/pitch"):
        step, octave = pitch.findtext("step"), pitch.findtext("octave")
        if step not in ("A", "B", "C", "D", "E", "F", "G") or octave is None:
            raise ValueError("invalid written pitch")
        alter = Fraction(pitch.findtext("alter", "0"))
        notes[(step, str(alter), int(octave))] += 1
    if not notes:
        raise ValueError("MusicXML has no pitched notes")
    return notes


def compare(reference, output):
    matched = sum((reference & output).values())
    expected, actual = sum(reference.values()), sum(output.values())
    return {"reference": expected, "output": actual, "matched": matched,
            "f1": 2 * matched / (expected + actual)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, required=True)
    parser.add_argument("--run", nargs=2, action="append", required=True, metavar=("LABEL", "DIRECTORY"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if len({label for label, _ in args.run}) != len(args.run):
        parser.error("run labels must be unique")
    root = Path(__file__).resolve().parents[4]
    cases_path = root / "benchmarks/cases/omr/openscore/cases.json"
    catalog_path = root / "benchmarks/dataset/metadata/openscore/catalog.json"
    cases = json.loads(cases_path.read_text())
    if digest(catalog_path) != cases["dataset_manifest_sha256"]:
        raise ValueError("catalog hash mismatch")
    catalog = {f["path"]: f for f in json.loads(catalog_path.read_text())["files"]}
    expected_ids = [c["id"] for c in cases["cases"]]
    report = {"scorer_sha256": digest(Path(__file__)), "cases_sha256": digest(cases_path),
              "catalog_sha256": digest(catalog_path), "runs": []}
    for label, raw in args.run:
        run = Path(raw)
        manifest = json.loads((run / "manifest.json").read_text())
        result = json.loads((run / "results.json").read_text())
        if manifest["cases_sha256"] != digest(cases_path) or manifest["sample_catalog_sha256"] != digest(catalog_path):
            raise ValueError(f"run provenance does not match: {label}")
        if [c["id"] for c in result["cases"]] != expected_ids:
            raise ValueError(f"incomplete or reordered run: {label}")
        rows = []
        for definition, outcome in zip(cases["cases"], result["cases"]):
            relative = definition["files"]["musicxml"]
            path = (args.data / relative).resolve()
            if not path.is_relative_to(args.data.resolve()) or digest(path) != catalog[relative]["sha256"]:
                raise ValueError(f"reference mismatch: {relative}")
            observed = outcome.get("input_sha256", {}).get("musicxml")
            if observed is not None and observed != catalog[relative]["sha256"]:
                raise ValueError(f"run used a different reference: {relative}")
            reference = pitches(path)
            row = {"id": definition["id"], "route_status": outcome["status"],
                   "reference_sha256": digest(path)}
            for role, filename in (("recognition", "recognized.musicxml"), ("final", "final.musicxml")):
                path = run / definition["id"] / filename
                if not path.is_file():
                    row[role] = {"status": "unavailable"}
                    continue
                if observed is None:
                    raise ValueError(f"run did not record its reference hash: {definition['id']}")
                recorded = outcome.get("exports", {}).get("musicxml", {}).get("sha256") if role == "final" else None
                if recorded and recorded != digest(path):
                    raise ValueError(f"artifact hash mismatch: {path}")
                try:
                    row[role] = {"status": "ok", "sha256": digest(path),
                                 "original_hash_recorded": bool(recorded), **compare(reference, pitches(path))}
                except (ValueError, ET.ParseError) as error:
                    row[role] = {"status": "unscored", "error_kind": type(error).__name__}
            rows.append(row)
        report["runs"].append({"label": label, "runner_sha256": manifest.get("runner_sha256"),
                               "cli_sha256": manifest.get("cli_sha256"), "cases": rows})
    args.output.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
