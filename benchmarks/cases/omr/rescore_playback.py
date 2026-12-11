"""Score missing reference playback metrics from verified OMR run artifacts."""

import argparse
import json
from pathlib import Path

from compare import load_run
from summarize import write_report
from run import CASES, ROOT, digest, evaluate, inputs, page_numbers, read_midi, reference_playback


def rescore(report, raw_runs, case_manifest, catalog_path, data, engine, artifacts):
    definition = json.loads(case_manifest.read_text())
    if digest(catalog_path) != definition["dataset_manifest_sha256"]:
        raise ValueError("sample catalog differs from the pinned page cases")
    catalog = {item["path"]: item for item in json.loads(catalog_path.read_text())["files"]}
    cases = {case["id"]: case for case in definition["cases"]}
    engine_sha = digest(engine / "resources.json")
    metric_sha = digest(ROOT / "benchmarks/pipeline/metrics.py")
    runs = {run["label"]: run for run in report["runs"]}
    for label, directory in raw_runs:
        target = runs[label]
        manifest, results = load_run(directory)
        for key in ("cases_sha256", "sample_catalog_sha256", "midi_reader_sha256",
                    "cli_sha256", "runner_sha256", "input_mode", "engine_resources_sha256"):
            if not manifest.get(key) or manifest[key] != target["provenance"].get(key):
                raise ValueError(f"{label}: incompatible {key}")
        if manifest["engine_resources_sha256"] != engine_sha:
            raise ValueError(f"{label}: reference engine resources differ")
        raw_cases = {case["id"]: case for case in results["cases"]}
        for row in target["cases"]:
            playback = row.get("playback", {})
            if playback.get("reference_status") != "unavailable" or row["status"] != "ok":
                continue
            case_id = row["id"]
            raw = raw_cases[case_id]
            path = directory / case_id / "playback.mid"
            case_definition = cases[case_id]
            files = inputs(case_definition, data, catalog)
            reference = files["musicxml"]
            ref_hash = digest(reference)
            midi_hash = digest(path)
            if any(case["input_sha256"]["musicxml"] != ref_hash
                   or case["exports"]["midi"]["sha256"] != midi_hash for case in (raw, row)):
                raise ValueError(f"{label}/{case_id}: reference or output hash differs")
            numbers = row["reference_measure_numbers"]
            expected_numbers = case_definition.get("measure_numbers")
            if expected_numbers is None:
                expected_numbers = page_numbers(files["annotations.json"], files["mei"])
            if numbers != raw["reference_measure_numbers"] or numbers != expected_numbers:
                raise ValueError(f"{label}/{case_id}: measure selection differs")
            work = artifacts / label / case_id
            work.mkdir(parents=True, exist_ok=False)
            ref_midi = reference_playback(reference, numbers, work, engine)
            notes = read_midi(path)["notes"]
            old_error = raw["playback"]["reference_error"]
            reason = ("invalid MIDI key metadata" if old_error.startswith("Could not decode key")
                      else "reference rendering unavailable")
            playback.update(
                reference_status="rescored",
                reference_notes=len(ref_midi["notes"]),
                metrics=evaluate(ref_midi["notes"], notes),
                reference_preparation=ref_midi["reference_preparation"],
                rescore={"previous_reference_issue": reason,
                         "renderer_sha256": digest(ROOT / "benchmarks/cases/omr/run.py"),
                         "metrics_sha256": metric_sha,
                         "script_sha256": digest(Path(__file__)),
                         "playback_midi_sha256": midi_hash,
                         "source_musicxml_sha256": ref_hash},
            )
            print(f"{label}/{case_id}: {len(ref_midi['notes'])} reference notes", flush=True)
        target["totals"]["reference_playback_scored"] = sum(
            "metrics" in row.get("playback", {}) for row in target["cases"]
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--run", nargs=2, metavar=("LABEL", "DIRECTORY"), action="append", required=True)
    parser.add_argument("--cases-manifest", type=Path, default=CASES)
    parser.add_argument("--catalog", type=Path, default=ROOT / "benchmarks/dataset/manifest.json")
    parser.add_argument("--data", type=Path, default=ROOT / "benchmarks/dataset/data")
    parser.add_argument("--engine", type=Path, default=ROOT / "vendor/lilypond/2.26.0-darwin-arm64")
    parser.add_argument("--artifacts", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = json.loads(args.report.read_text())
    rescore(report, [(label, Path(path)) for label, path in args.run], args.cases_manifest,
            args.catalog, args.data, args.engine.resolve(), args.artifacts.resolve())
    write_report(args.output, report)


if __name__ == "__main__":
    main()
