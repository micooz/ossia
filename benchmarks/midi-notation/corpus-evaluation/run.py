"""Run a pinned corpus through an isolated Ossia backend and compare score playback."""

import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

from metrics import evaluate, guitar_ledger_estimate, notation_complexity, pitch_retention, read_midi


ROOT = Path(__file__).resolve().parents[3]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_corpus(manifest, data_dir, output_dir, cli, engine, static, port, beat_model):
    output_dir.mkdir(parents=True, exist_ok=False)
    manifest_bytes = manifest.read_bytes()
    manifest_hash = hashlib.sha256(manifest_bytes).hexdigest()
    metrics_hash = digest(Path(__file__).with_name("metrics.py"))
    cases = json.loads(manifest_bytes)
    rows = []
    with tempfile.TemporaryDirectory(prefix="ossia-notation-benchmark-") as home:
        # Keep the backend and workers on one binary while other builds run.
        binary = Path(home) / "ossia-benchmark"
        shutil.copy2(cli, binary)
        binary_hash = digest(binary)
        model_hashes = None
        if beat_model:
            target = Path(home) / "models/audio/beat-this" / beat_model.name
            target.mkdir(parents=True)
            model_hashes = {}
            for name in ("beat_this_final0.onnx", "logmel.onnx"):
                model_hashes[name] = digest(beat_model / name)
                shutil.copyfile(beat_model / name, target / name)
            (Path(home) / "preferences.json").write_text(json.dumps({"schemaVersion": 1, "theme": "system", "trayClickAction": "window", "beatThisEnabled": True}))
        command = [str(binary), "--home", home, "--port", str(port), "--engine-root", str(engine), "--static-dir", str(static)]

        def call(name, args=None):
            cmd = command + [name] + ([json.dumps(args)] if args is not None else [])
            process = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
            if process.returncode:
                raise RuntimeError(f"{name} failed: {process.stdout.strip()} {process.stderr.strip()}")
            value = json.loads(process.stdout)
            if value.get("error") and not value.get("state"):
                raise RuntimeError(value["error"])
            return value

        def wait(job):
            while job.get("state") in ("queued", "running"):
                job = call("job", {"action": "get", "jobId": job["jobId"], "waitMs": 30000})["job"]
            if job.get("state") != "done":
                raise RuntimeError(job.get("error") or job)
            return job

        try:
            for case in cases:
                start = time.monotonic()
                name = case["id"]
                case_dir = output_dir / name
                case_dir.mkdir()
                row = {"id": name, "group": case["group"]}
                rows.append(row)
                try:
                    paths = {}
                    for role, info in case["files"].items():
                        path = (data_dir / info["path"]).resolve()
                        actual = digest(path)
                        if actual != info["sha256"]:
                            raise ValueError(f"{role} SHA-256 mismatch: {path}")
                        paths[role] = path
                    args = {"path": str(paths["input"]), "midiNotation": case.get("midiNotation", {"engine": "ossia", "beatSource": "midi"}), "waitMs": 30000}
                    initial = wait(call("import", args))
                    report = initial["result"]["report"]
                    row["report"] = {k: report.get(k) for k in ("status", "losses", "blocking", "playbackError", "measures", "voices", "noteEvents")}
                    if report["status"] == "needs-confirmation":
                        if report.get("playbackError"):
                            raise RuntimeError(f"playback unavailable: {report['playbackError']}")
                        args["confirmation"] = report["confirmation"]
                        initial = wait(call("import", args))
                    document = initial["result"].get("document")
                    if not document:
                        raise RuntimeError(f"import produced no score: {report}")
                    row["music"] = initial["result"].get("music")
                    row["notation_complexity"] = notation_complexity(row["music"])
                    source = {"kind": "version", "versionId": document["headVersionId"]}
                    for fmt, filename in (("midi", "output.mid"), ("pdf", "output.pdf"), ("ly", "output.ly")):
                        target = case_dir / filename
                        wait(call("output", {"source": source, "format": fmt, "outputPath": str(target), "waitMs": 30000}))
                    reference = read_midi(paths["reference_midi"])
                    input_midi = read_midi(paths["input"])
                    output = read_midi(case_dir / "output.mid")
                    row["metrics"] = evaluate(reference["notes"], output["notes"])
                    row["input_pitch_retention"] = pitch_retention(input_midi["notes"], output["notes"])
                    if case.get("instrument") == "guitar":
                        row["guitar_ledger_estimate"] = guitar_ledger_estimate(output["notes"], (case_dir / "output.ly").read_text())
                    row["zero_duration_notes_excluded"] = {"reference": reference["zero_duration_notes_excluded"], "output": output["zero_duration_notes_excluded"]}
                    row["meter_reference"] = [list(map(str, v)) for v in reference["time_signatures"]]
                    row["meter_output"] = [list(map(str, v)) for v in output["time_signatures"]]
                    row["key_reference"] = [list(map(str, v)) for v in reference["keys"]]
                    row["key_output"] = [list(map(str, v)) for v in output["keys"]]
                    row["status"] = "ok"
                except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as exc:
                    row["status"] = "error"
                    row["error"] = str(exc)
                row["seconds"] = round(time.monotonic()-start, 2)
                print(name, row["status"], row.get("metrics", {}).get("onset_and_duration", {}).get("f1"), row.get("error", ""), flush=True)
                (output_dir / "results.json").write_text(json.dumps({"manifest_sha256": manifest_hash, "metrics_sha256": metrics_hash, "cli_sha256": binary_hash, "engine_manifest_sha256": digest(engine / "resources.json"), "beat_model_sha256": model_hashes, "cases": rows}, indent=2, ensure_ascii=False) + "\n")
        finally:
            try:
                call("stop")
            except (OSError, subprocess.SubprocessError, ValueError, RuntimeError):
                pass
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--data-dir", type=Path, required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    parser.add_argument("--cli", type=Path, default=ROOT / "target/debug/ossia-desktop")
    parser.add_argument("--engine", type=Path, default=ROOT / "vendor/lilypond/2.26.0-darwin-arm64")
    parser.add_argument("--static", type=Path, default=ROOT / "packages/ui/dist")
    parser.add_argument("--port", type=int, default=18628)
    parser.add_argument("--beat-model-dir", type=Path, help="installed Beat This! revision directory")
    args = parser.parse_args()
    rows = run_corpus(args.manifest.resolve(), args.data_dir.resolve(), args.output_dir.resolve(), args.cli.resolve(), args.engine.resolve(), args.static.resolve(), args.port, args.beat_model_dir.resolve() if args.beat_model_dir else None)
    raise SystemExit(any(row["status"] != "ok" for row in rows))


if __name__ == "__main__":
    main()
