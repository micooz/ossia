"""Recalculate audio corpus metrics from retained artifacts without reimporting."""

import argparse
import hashlib
import json
import platform
import wave
from pathlib import Path
from importlib.metadata import version

from audio_metrics import evaluate_seconds, read_seconds
from metrics import evaluate, guitar_ledger_estimate, notation_complexity, read_midi


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def rescore(recorded, manifest, data_dir, run_dir):
    definitions = {case["id"]: case for case in manifest}
    if len(definitions) != len(manifest):
        raise ValueError("duplicate case IDs in manifest")
    checks = []
    for row in recorded["cases"]:
        case = definitions[row["id"]]
        if "modelService" not in case:
            raise ValueError(f"not an audio case: {row['id']}")
        if row.get("status") == "ok" and not all(key in row for key in ("transcription_metrics", "playback_performance_metrics")):
            raise ValueError(f"successful audio case lacks stage metrics: {row['id']}")
        if row.get("status") == "ok" and "reference_midi" in case["files"] and "metrics" not in row:
            raise ValueError(f"successful audio case lacks score metrics: {row['id']}")
        stages = {"transcription_metrics": "transcription.mid", "playback_performance_metrics": "output.mid", "metrics": "output.mid"}
        needed = {filename for field, filename in stages.items() if field in row}
        if "guitar_ledger_estimate" in row:
            needed.update(("output.mid", "output.ly"))
        if "notation_complexity" in row:
            row["notation_complexity"] = notation_complexity(row.get("music"))
        if not needed:
            continue
        paths = {}
        for role in ("input", "performance_reference", *(["reference_midi"] if "metrics" in row else [])):
            info = case["files"][role]
            path = data_dir / info["path"]
            if digest(path) != info["sha256"]:
                raise ValueError(f"{role} SHA-256 mismatch: {path}")
            paths[role] = path
        observed = {}
        original = row.get("artifact_sha256", {})
        for filename in sorted(needed):
            path = run_dir / row["id"] / filename
            actual = digest(path)
            if filename in original and actual != original[filename]:
                raise ValueError(f"artifact SHA-256 mismatch: {path}")
            observed[filename] = {"sha256": actual, "original_hash_recorded": filename in original}
        with wave.open(str(paths["input"]), "rb") as wav:
            duration = wav.getnframes() / wav.getframerate()
        performance = read_seconds(paths["performance_reference"], duration)
        directory = run_dir / row["id"]
        if "transcription_metrics" in row:
            row["transcription_metrics"] = evaluate_seconds(performance, read_seconds(directory / "transcription.mid"))
        if "playback_performance_metrics" in row:
            row["playback_performance_metrics"] = evaluate_seconds(performance, read_seconds(directory / "output.mid"))
        if "metrics" in row:
            reference, output = read_midi(paths["reference_midi"]), read_midi(directory / "output.mid")
            row["metrics"] = evaluate(reference["notes"], output["notes"])
            row["zero_duration_notes_excluded"] = {"reference": reference["zero_duration_notes_excluded"], "output": output["zero_duration_notes_excluded"]}
            for label, parsed in (("reference", reference), ("output", output)):
                row[f"meter_{label}"] = [list(map(str, value)) for value in parsed["time_signatures"]]
                row[f"key_{label}"] = [list(map(str, value)) for value in parsed["keys"]]
        if "guitar_ledger_estimate" in row:
            output = read_midi(directory / "output.mid")
            row["guitar_ledger_estimate"] = guitar_ledger_estimate(output["notes"], (directory / "output.ly").read_text())
        checks.append({"id": row["id"], "artifacts": observed})
    recorded["metrics_sha256"] = digest(Path(__file__).with_name("metrics.py"))
    recorded["audio_metrics_sha256"] = digest(Path(__file__).with_name("audio_metrics.py"))
    recorded["scoring_environment"] = {"platform": platform.platform(), "machine": platform.machine(),
                                       "python": platform.python_version(), "mido": version("mido")}
    recorded["rescoring"] = {"script_sha256": digest(Path(__file__)), "artifacts": checks}
    return recorded


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("manifest", "data-dir", "run-dir", "output"):
        parser.add_argument(f"--{arg}", required=True, type=Path)
    args = parser.parse_args()
    manifest_bytes = args.manifest.read_bytes()
    recorded = json.loads((args.run_dir / "results.json").read_text())
    if hashlib.sha256(manifest_bytes).hexdigest() != recorded["manifest_sha256"]:
        raise SystemExit("manifest differs from the recorded run")
    result = rescore(recorded, json.loads(manifest_bytes), args.data_dir, args.run_dir)
    contents = json.dumps(result, indent=2, ensure_ascii=False) + "\n"
    with args.output.open("x", encoding="utf-8") as output:
        output.write(contents)


if __name__ == "__main__":
    main()
