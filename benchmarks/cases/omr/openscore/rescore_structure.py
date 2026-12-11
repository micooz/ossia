"""Rescore retained OpenScore MusicXML with measure-local event diagnostics."""

import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from structure import compare
from pitch_bag import digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", required=True, type=Path)
    parser.add_argument("--run", nargs=2, action="append", required=True, metavar=("LABEL", "DIRECTORY"))
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if len({label for label, _ in args.run}) != len(args.run):
        parser.error("run labels must be unique")
    root = Path(__file__).resolve().parent
    repo = root.parents[3]
    cases_path = repo / "benchmarks/cases/omr/openscore/cases.json"
    catalog_path = repo / "benchmarks/dataset/metadata/openscore/catalog.json"
    definition = json.loads(cases_path.read_text())
    if digest(catalog_path) != definition["dataset_manifest_sha256"]:
        raise ValueError("catalog hash mismatch")
    catalog = {item["path"]: item for item in json.loads(catalog_path.read_text())["files"]}
    cases = definition["cases"]
    report = {"scorer_sha256": digest(root.parent / "structure.py"), "script_sha256": digest(Path(__file__)),
              "cases_sha256": digest(cases_path), "catalog_sha256": digest(catalog_path), "runs": []}
    for label, raw in args.run:
        run = Path(raw)
        manifest = json.loads((run / "manifest.json").read_text())
        results = json.loads((run / "results.json").read_text())
        if manifest["cases_sha256"] != digest(cases_path) or manifest["sample_catalog_sha256"] != digest(catalog_path):
            raise ValueError(f"run provenance differs: {label}")
        if [row["id"] for row in results["cases"]] != [case["id"] for case in cases]:
            raise ValueError(f"incomplete run: {label}")
        rows = []
        for case, recorded in zip(cases, results["cases"]):
            relative = case["files"]["musicxml"]
            reference = (args.data / relative).resolve()
            if not reference.is_relative_to(args.data.resolve()) or digest(reference) != catalog[relative]["sha256"]:
                raise ValueError(f"reference differs: {relative}")
            observed = recorded.get("input_sha256", {}).get("musicxml")
            if observed is not None and observed != digest(reference):
                raise ValueError(f"run reference differs: {case['id']}")
            row = {"id": case["id"], "route_status": recorded["status"], "reference_sha256": digest(reference)}
            for kind, filename in (("recognition", "recognized.musicxml"), ("final", "final.musicxml")):
                artifact = run / case["id"] / filename
                if not artifact.is_file():
                    row[kind] = {"status": "unavailable"}
                    continue
                if observed is None:
                    raise ValueError(f"reference hash not recorded: {case['id']}")
                recorded_hash = recorded.get("exports", {}).get("musicxml", {}).get("sha256") if kind == "final" else None
                if recorded_hash and recorded_hash != digest(artifact):
                    raise ValueError(f"artifact differs: {artifact}")
                row[kind] = {"sha256": digest(artifact), "original_hash_recorded": bool(recorded_hash),
                             **compare(reference, artifact, case["measure_numbers"])}
            rows.append(row)
        report["runs"].append({"label": label, "runner_sha256": manifest.get("runner_sha256"),
                               "cli_sha256": manifest.get("cli_sha256"), "cases": rows})
    with args.output.open("x", encoding="utf-8") as output:
        json.dump(report, output, indent=2, ensure_ascii=False)
        output.write("\n")


if __name__ == "__main__":
    main()
