"""Compare raw Beat This! peaks with dataset-provided performance beats."""

import argparse
import hashlib
import json
import math
import platform
import statistics
import subprocess
import time
import wave
from pathlib import Path


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def reference_beats(path, duration):
    data = json.loads(path.read_text())
    annotations = [item for item in data["annotations"] if item["namespace"] == "beat_position"]
    if len(annotations) != 1:
        raise ValueError("expected one beat_position annotation")
    beats, downbeats = [], []
    for event in annotations[0]["data"]:
        value, position = float(event["time"]), event["value"]["position"]
        if not math.isfinite(value) or value < 0 or not isinstance(position, int) or position < 1:
            raise ValueError("invalid beat annotation")
        if value <= duration:
            beats.append(value)
            if position == 1:
                downbeats.append(value)
    if not beats or beats != sorted(set(beats)):
        raise ValueError("reference beats must be nonempty and strictly increasing")
    return beats, downbeats


def match(reference, detected, tolerance=0.07):
    if tolerance <= 0 or not math.isfinite(tolerance):
        raise ValueError("tolerance must be positive and finite")
    for values in (reference, detected):
        if any(not math.isfinite(x) or x < 0 for x in values) or values != sorted(set(values)):
            raise ValueError("times must be finite, nonnegative and strictly increasing")
    i = j = 0
    errors = []
    while i < len(reference) and j < len(detected):
        delta = detected[j] - reference[i]
        if delta < -tolerance:
            j += 1
        elif delta > tolerance:
            i += 1
        else:
            errors.append(delta)
            i += 1
            j += 1
    matched = len(errors)
    reference_interval = statistics.median(b - a for a, b in zip(reference, reference[1:])) if len(reference) > 1 else None
    output_interval = statistics.median(b - a for a, b in zip(detected, detected[1:])) if len(detected) > 1 else None
    return {"reference": len(reference), "output": len(detected), "matched": matched,
            "missed": len(reference) - matched, "extra": len(detected) - matched,
            "precision": matched / len(detected) if detected else None,
            "recall": matched / len(reference) if reference else None,
            "f1": 2 * matched / (len(reference) + len(detected)) if reference or detected else None,
            "median_error_seconds": statistics.median(errors) if errors else None,
            "median_reference_interval_seconds": reference_interval,
            "median_output_interval_seconds": output_interval,
            "interval_ratio": output_interval / reference_interval if reference_interval and output_interval else None}


def run(manifest, data_dir, output_dir, worker, model_dir, timeout):
    output_dir.mkdir(parents=True, exist_ok=False)
    model_files = [model_dir / "logmel.onnx", model_dir / "beat_this_final0.onnx"]
    report = {"scope": "raw Beat This! peaks on original WAV; not final notation grid",
              "reference": "GuitarSet beat_position annotations; not independently manually audited",
              "tolerance_seconds": 0.07, "manifest_sha256": digest(manifest),
              "worker_sha256": digest(worker), "model_sha256": {p.name: digest(p) for p in model_files},
              "scorer_sha256": digest(Path(__file__)), "platform": platform.platform(), "cases": []}
    for case in json.loads(manifest.read_text()):
        row = {"id": case["id"], "performer": case.get("performer"), "playing_style": case.get("playing_style")}
        report["cases"].append(row)
        try:
            paths = {}
            for role in ("input", "annotations"):
                info = case["files"][role]
                path = (data_dir / info["path"]).resolve()
                if not path.is_relative_to(data_dir.resolve()) or digest(path) != info["sha256"]:
                    raise ValueError(f"{role} hash mismatch")
                paths[role] = path
            row["input_sha256"] = {role: digest(path) for role, path in paths.items()}
            with wave.open(str(paths["input"]), "rb") as wav:
                duration = wav.getnframes() / wav.getframerate()
            reference, downbeats = reference_beats(paths["annotations"], duration)
            directory = output_dir / case["id"]
            directory.mkdir()
            started = time.monotonic()
            result = subprocess.run([str(worker), "__audio_worker", "beat-this", *(str(p) for p in model_files),
                                     str(paths["input"]), str(directory / "beats.json")],
                                    capture_output=True, text=True, timeout=timeout)
            (directory / "worker.log").write_text(result.stdout + result.stderr)
            row["seconds"] = round(time.monotonic() - started, 2)
            if result.returncode:
                raise RuntimeError("beat worker failed")
            raw = directory / "beats.json"
            predictions = json.loads(raw.read_text())
            row["artifact_sha256"] = digest(raw)
            row["beats"] = match(reference, predictions["beats"])
            row["downbeats"] = match(downbeats, predictions["downbeats"])
            row["status"] = "ok"
        except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as error:
            row["status"] = "error"
            row["error_kind"] = type(error).__name__
        print(row["id"], row["status"], flush=True)
        (output_dir / "results.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("manifest", "data-dir", "output-dir", "worker", "model-dir"):
        parser.add_argument(f"--{arg}", type=Path, required=True)
    parser.add_argument("--timeout", type=float, default=600)
    args = parser.parse_args()
    if not 0 < args.timeout < float("inf"):
        parser.error("timeout must be positive and finite")
    result = run(args.manifest.resolve(), args.data_dir.resolve(), args.output_dir.resolve(),
                 args.worker.resolve(), args.model_dir.resolve(), args.timeout)
    raise SystemExit(any(case["status"] != "ok" for case in result["cases"]))
