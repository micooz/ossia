"""Recalculate MIDI corpus metrics without repeating imports."""

import argparse
import hashlib
import json
import platform
from pathlib import Path
from importlib.metadata import version

from metrics import evaluate, guitar_ledger_estimate, notation_complexity, pitch_retention, read_midi, read_score_midi


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", required=True, type=Path)
    parser.add_argument("--data-dir", required=True, type=Path)
    parser.add_argument("--run-dir", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if args.output.exists():
        raise SystemExit("refusing to overwrite a result")
    recorded = json.loads((args.run_dir / "results.json").read_text())
    manifest_bytes = args.manifest.read_bytes()
    if hashlib.sha256(manifest_bytes).hexdigest() != recorded["manifest_sha256"]:
        raise SystemExit("manifest differs from the recorded run")
    cases = {case["id"]: case for case in json.loads(manifest_bytes)}
    for row in recorded["cases"]:
        path = args.run_dir / row["id"] / "output.mid"
        if not path.is_file():
            continue
        case = cases[row["id"]]
        reference_info = case["files"]["reference_midi"]
        reference_file = args.data_dir / reference_info["path"]
        if hashlib.sha256(reference_file.read_bytes()).hexdigest() != reference_info["sha256"]:
            raise SystemExit(f"reference checksum mismatch: {reference_file}")
        source = path.with_suffix(".ly")
        hashes = row.get("artifact_sha256", {})
        for artifact in (source, path):
            if artifact.name in hashes and hashlib.sha256(artifact.read_bytes()).hexdigest() != hashes[artifact.name]:
                raise SystemExit(f"artifact checksum mismatch: {artifact}")
        reference = read_midi(reference_file)
        output = read_score_midi(path, source.read_text() if source.exists() else "")
        row["notation_complexity"] = notation_complexity(row.get("music"))
        row["metrics"] = evaluate(reference["notes"], output["notes"])
        input_info = case["files"]["input"]
        input_file = args.data_dir / input_info["path"]
        if hashlib.sha256(input_file.read_bytes()).hexdigest() != input_info["sha256"]:
            raise SystemExit(f"input checksum mismatch: {input_file}")
        row["input_pitch_retention"] = pitch_retention(read_midi(input_file)["notes"], output["notes"])
        if case.get("instrument") == "guitar" and (path.parent / "output.ly").is_file():
            row["guitar_ledger_estimate"] = guitar_ledger_estimate(output["notes"], (path.parent / "output.ly").read_text())
        row["zero_duration_notes_excluded"] = {"reference": reference["zero_duration_notes_excluded"], "output": output["zero_duration_notes_excluded"]}
        for label, parsed in (("reference", reference), ("output", output)):
            row[f"meter_{label}"] = [list(map(str, value)) for value in parsed["time_signatures"]]
            row[f"key_{label}"] = [list(map(str, value)) for value in parsed["keys"]]
        if row.get("error", "").startswith("zero-length MIDI note:"):
            row["original_metric_error"] = row.pop("error")
            row["status"] = "ok"
    recorded["metrics_sha256"] = hashlib.sha256(Path(__file__).with_name("metrics.py").read_bytes()).hexdigest()
    recorded["scoring_environment"] = {"platform": platform.platform(), "machine": platform.machine(),
                                       "python": platform.python_version(), "mido": version("mido")}
    args.output.write_text(json.dumps(recorded, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
