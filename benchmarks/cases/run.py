"""Run a pinned corpus through an isolated Ossia backend and compare score playback."""

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time
import wave
from importlib.metadata import version
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PIPELINE = ROOT / "benchmarks/pipeline"
DEFAULT_CONVERTER = "ossia"
sys.path.insert(0, str(PIPELINE))
from metrics import compare_pedal, evaluate, guitar_ledger_estimate, notation_complexity, pitch_retention, read_midi, read_score_midi
from audio_metrics import notation_timing, evaluate_pedal, evaluate_pianovam_labels, evaluate_seconds, read_seconds
from backend import start_backend, stop_backend
import quality


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def wait_for_job(job, call, timeout, clock=time.monotonic):
    deadline = clock() + timeout
    try:
        while job.get("state") in ("queued", "running"):
            remaining = deadline - clock()
            if remaining <= 0:
                raise TimeoutError("job timed out")
            job = call("job", {"action": "get", "jobId": job["jobId"],
                               "waitMs": max(1, min(30000, int(remaining * 1000)))},
                       timeout=min(120, remaining))["job"]
    except (TimeoutError, subprocess.TimeoutExpired) as error:
        try:
            reply = call("job", {"action": "cancel", "jobId": job["jobId"], "waitMs": 5000}, timeout=10)
            detail = f"cancellation state: {reply.get('job', {}).get('state', 'unknown')}"
        except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as cancel_error:
            detail = f"cancellation failed: {cancel_error}"
        raise TimeoutError(f"job timed out; {detail}") from error
    if job.get("state") != "done":
        raise RuntimeError(job.get("error") or job)
    return job


def pedal_roundtrip(xml, target, before, converter, call, wait):
    """Reimport the exported score and compare rendered pedal events, not the raw performance."""
    args = {"path": str(xml), "musicxmlConverter": converter, "waitMs": 30000}
    result = wait(call("import", args))["result"]
    if result["report"]["status"] == "needs-confirmation":
        args["confirmation"] = result["report"]["confirmation"]
        result = wait(call("import", args))["result"]
    if not result.get("document") or result["report"].get("musicxmlConverter") != converter:
        raise RuntimeError(f"MusicXML pedal reimport failed: {result['report'].get('blocking')}")
    source = {"kind": "version", "versionId": result["document"]["headVersionId"]}
    wait(call("output", {"source": source, "format": "midi", "outputPath": str(target), "waitMs": 30000}))
    return compare_pedal(before, read_midi(target)["pedal"])


def run_corpus(manifest, data_dir, output_dir, cli, engine, static, port, beat_model, duet_model=None, audio_model=None, audio_service=None, timeout=600, pedal_reference=None, converter=DEFAULT_CONVERTER):
    output_dir.mkdir(parents=True, exist_ok=False)
    manifest_bytes = manifest.read_bytes()
    manifest_hash = hashlib.sha256(manifest_bytes).hexdigest()
    metrics_hash = digest(PIPELINE / "metrics.py")
    runner_hash = digest(Path(__file__))
    scoring_environment = {"platform": platform.platform(), "machine": platform.machine(),
                           "python": platform.python_version(), "mido": version("mido")}
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    tracked_diff = subprocess.check_output(["git", "diff", "HEAD", "--binary"], cwd=ROOT)
    dirty = bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT))
    (output_dir / "source.diff").write_bytes(tracked_diff)
    shutil.copyfile(manifest, output_dir / "manifest.json")
    for path in (Path(__file__), PIPELINE / "quality.py", PIPELINE / "metrics.py", PIPELINE / "audio_metrics.py", PIPELINE / "backend.py"):
        shutil.copyfile(path, output_dir / path.name)
    cases = json.loads(manifest_bytes)
    rows = []
    with tempfile.TemporaryDirectory(prefix="ossia-notation-benchmark-") as home:
        # Keep the backend and workers on one binary while other builds run.
        binary = Path(home) / ("ossia-benchmark.exe" if os.name == "nt" else "ossia-benchmark")
        shutil.copy2(cli, binary)
        binary_hash = digest(binary)
        model_hashes = None
        preferences = {"schemaVersion": 1, "theme": "system", "trayClickAction": "window"}
        if beat_model:
            target = Path(home) / "models/audio/beat-this" / beat_model.name
            target.mkdir(parents=True)
            model_hashes = {}
            for name in ("beat_this_final0.onnx", "logmel.onnx"):
                model_hashes[name] = digest(beat_model / name)
                shutil.copyfile(beat_model / name, target / name)
            preferences["beatThisEnabled"] = True
        duet_hashes = None
        if duet_model:
            target = Path(home) / "models/audio/duet" / duet_model.name
            target.mkdir(parents=True)
            duet_hashes = {}
            for name in ("encoder.onnx", "decoder-cached.onnx", "cross-cache.onnx"):
                duet_hashes[name] = digest(duet_model / name)
                shutil.copyfile(duet_model / name, target / name)
            preferences["duetEnabled"] = True
        audio_hashes = None
        if audio_model:
            family = "muscriptor" if audio_service.startswith("muscriptor-") else audio_service
            target = Path(home) / "models/audio" / family / audio_model.name
            if audio_service.startswith("muscriptor-") and audio_service != "muscriptor-medium-int4":
                target = Path(home) / "models/audio" / family / audio_model.parent.name / audio_model.name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copytree(audio_model, target)
            audio_hashes = {p.name: digest(p) for p in sorted(target.iterdir()) if p.is_file()}
            if family == "dettato":
                preferences["dettatoEnabled"] = True
            elif family == "mobimml-piano":
                preferences["mobimmlPianoEnabled"] = True
            else:
                preferences["muscriptorEnabled"] = True
                preferences["muscriptorModels"] = [audio_service.removeprefix("muscriptor-")]
        (Path(home) / "preferences.json").write_text(json.dumps(preferences))
        command = [str(binary), "--home", home, "--port", str(port), "--engine-root", str(engine), "--static-dir", str(static)]

        def call(name, args=None, timeout=120):
            cmd = command + [name] + ([json.dumps(args)] if args is not None else [])
            process = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
            if process.returncode:
                raise RuntimeError(f"{name} failed: {process.stdout.strip()} {process.stderr.strip()}")
            value = json.loads(process.stdout)
            if value.get("error") and not value.get("state"):
                raise RuntimeError(value["error"])
            return value

        def wait(job):
            return wait_for_job(job, call, timeout)

        backend = start_backend(command, home, output_dir / "backend.log")
        try:
            for case in cases:
                start = time.monotonic()
                name = case["id"]
                case_dir = output_dir / name
                case_dir.mkdir()
                row = {"id": name, "group": case["group"], "split": case.get("split"), "stage": "input", "musicxmlConverter": converter, "midiNotation": case.get("midiNotation", {"engine": "ossia", "beatSource": "midi"}), "files": case["files"]}
                rows.append(row)
                timings = row["stage_seconds"] = {}
                try:
                    paths = {}
                    row["input_sha256"] = {}
                    for role, info in case["files"].items():
                        path = (data_dir / info["path"]).resolve()
                        actual = digest(path)
                        row["input_sha256"][role] = actual
                        if actual != info["sha256"]:
                            raise ValueError(f"{role} SHA-256 mismatch: {path}")
                        paths[role] = path
                    low_rate = case.get("trial", {}).get("mode") == "low-rate"
                    if low_rate:
                        derived = case_dir / "low-rate.wav"
                        subprocess.run(["ffmpeg", "-v", "error", "-i", str(paths["input"]), "-ar", "22050", str(derived)], check=True)
                        paths["input"] = derived
                        row["derived_input_sha256"] = digest(derived)
                        row["artifact_sha256"] = {derived.name: row["derived_input_sha256"]}
                    args = {"path": str(paths["input"]), "musicxmlConverter": converter, "midiNotation": case.get("midiNotation", {"engine": "ossia", "beatSource": "midi"}), "waitMs": 30000}
                    if "modelService" in case:
                        if case["modelService"] != audio_service:
                            raise ValueError("case requires a different audio service")
                        args["modelService"] = audio_service
                        if "audioOptions" in case:
                            args["audioOptions"] = case["audioOptions"]
                    timings["input"] = time.monotonic()-start
                    row["stage"] = "import"
                    begin = time.monotonic()
                    initial = wait(call("import", args))
                    timings["import"] = time.monotonic()-begin
                    report = initial["result"]["report"]
                    row["report"] = {k: report.get(k) for k in ("status", "losses", "blocking", "playbackError", "measures", "voices", "noteEvents", "modelsUsed", "midiNotation", "musicxmlConverter", "engineBuildId", "audioModel", "audioSourceFormat")}
                    row["stage"] = "routing"
                    if report.get("musicxmlConverter") != converter:
                        raise RuntimeError("observed MusicXML converter does not match the requested converter")
                    if "trial" in case:
                        quality.verify_route(case, report, audio_service, audio_model)
                        row["routing_verified"] = True
                        if low_rate and not any("skipped drum detection" in loss for loss in report["losses"]):
                            row["stage"] = "drum-warning"
                            raise ValueError("missing low-rate drum warning")
                    row["stage"] = "import"
                    if "modelService" in case:
                        row["stage"] = "transcription-score"
                        transcription = report.get("audioSource")
                        if not transcription or report.get("audioSourceFormat") != "midi":
                            raise RuntimeError("audio transcription MIDI was not retained")
                        shutil.copyfile(transcription, case_dir / "transcription.mid")
                        row.setdefault("artifact_sha256", {})["transcription.mid"] = digest(case_dir / "transcription.mid")
                        with wave.open(str(paths["input"]), "rb") as wav:
                            audio_seconds = wav.getnframes() / wav.getframerate()
                        performance = quality.remap_drums(read_seconds(paths["performance_reference"], audio_seconds), case.get("drumMap", {}))
                        transcribed = read_seconds(case_dir / "transcription.mid")
                        row["transcription_metrics"] = evaluate_seconds(performance, transcribed)
                        if case.get("evaluateAssignment") and any(not n.drum for n in performance):
                            row["assignment"] = quality.assigned(paths["performance_reference"],case_dir/"transcription.mid",True,audio_seconds)
                    if report["status"] == "needs-confirmation":
                        row["stage"] = "confirmation"
                        if report.get("playbackError"):
                            raise RuntimeError(f"playback unavailable: {report['playbackError']}")
                        args["confirmation"] = report["confirmation"]
                        begin = time.monotonic()
                        initial = wait(call("import", args))
                        timings["confirm"] = time.monotonic()-begin
                        final = initial["result"]["report"]
                        if "trial" in case and any(final.get(k) != report.get(k) for k in ("musicxmlConverter","midiNotation","audioModel")):
                            row["stage"] = "routing"
                            raise ValueError("confirmation changed route")
                    document = initial["result"].get("document")
                    if not document:
                        raise RuntimeError(f"import produced no score: {report}")
                    row["music"] = initial["result"].get("music")
                    row["notation_complexity"] = notation_complexity(row["music"])
                    source = {"kind": "version", "versionId": document["headVersionId"]}
                    for fmt, filename in (("midi", "output.mid"), ("pdf", "output.pdf"), ("ly", "output.ly")):
                        row["stage"] = f"export-{fmt}"
                        begin = time.monotonic()
                        target = case_dir / filename
                        wait(call("output", {"source": source, "format": fmt, "outputPath": str(target), "waitMs": 30000}))
                        if not target.stat().st_size:
                            raise ValueError("empty export")
                        row.setdefault("artifact_sha256", {})[filename] = digest(target)
                        timings[fmt] = time.monotonic()-begin
                    row["stage"] = "score"
                    output = read_score_midi(case_dir / "output.mid", (case_dir / "output.ly").read_text())
                    if output["lead_in_ticks"]:
                        row["lead_in_ticks"] = output["lead_in_ticks"]
                    if "trial" in case and not output["notes"]:
                        raise ValueError("no sounding events")
                    duet = row["midiNotation"].get("engine") == "duet"
                    measure_timing = ("trial" in case or duet) and case.get("selectedProgram") is None
                    if measure_timing or "modelService" in case:
                        played = read_seconds(case_dir / "output.mid")
                    if measure_timing:
                        source_notes = transcribed if "modelService" in case else read_seconds(paths["input"])
                        row["notation_timing"] = notation_timing(source_notes, played)
                        if duet:
                            row["duet_timing"] = row["notation_timing"]
                    if "reference_midi" in paths:
                        reference = read_midi(paths["reference_midi"])
                        if case.get("selectedProgram") is not None:
                            row["selection"] = quality.assigned(paths["reference_midi"], case_dir/"output.mid", selected=case["selectedProgram"])
                        else:
                            row["metrics"] = evaluate(reference["notes"], output["notes"])
                        if "trial" in case:
                            visual = paths.get("reference_visual")
                            begin=time.monotonic()
                            if visual and visual.suffix == ".musicxml" and "selectedProgram" not in case:
                                row["written"]=quality.written(visual,case_dir,engine)
                            else:
                                row["written"] = {"reason":"no matching written reference for these parts"}
                            timings["written"] = time.monotonic() - begin
                            if case.get("group") == "asap":
                                try:
                                    if "pickup_quarters" not in row["written"]:
                                        raise ValueError("written pickup unavailable")
                                    row["grid"] = quality.score_grid(
                                        paths["annotations"], case_dir / "output.mid",
                                        pickup=row["written"]["pickup_quarters"],
                                        lead_ticks=output["lead_in_ticks"],
                                        offset=row.get("notation_timing", {}).get("offset_seconds"),
                                    )
                                except ValueError as exc:
                                    row["grid"] = {"reason": str(exc)}
                        row["zero_duration_notes_excluded"] = {"reference": reference["zero_duration_notes_excluded"], "output": output["zero_duration_notes_excluded"]}
                        row["meter_reference"] = [list(map(str, v)) for v in reference["time_signatures"]]
                        row["key_reference"] = [list(map(str, v)) for v in reference["keys"]]
                    if "modelService" in case:
                        row["playback_performance_metrics"] = evaluate_seconds(performance, played)
                        if pedal_reference == "key-release":
                            row["pedal_reference_policy"] = pedal_reference
                            row["transcription_pedal_metrics"] = evaluate_pedal(paths["performance_reference"], case_dir / "transcription.mid", audio_seconds)
                            row["playback_pedal_metrics"] = evaluate_pedal(paths["performance_reference"], case_dir / "output.mid", audio_seconds)
                        if "author_note_labels" in paths:
                            if case.get("authorNoteLabelsFormat") != "pianovam-tsv":
                                raise ValueError("unsupported author note label format")
                            row["author_frame_reference_sha256"] = case["files"]["author_note_labels"]["sha256"]
                            row["author_frame_metrics"] = evaluate_pianovam_labels(paths["author_note_labels"], paths["performance_reference"], case_dir / "transcription.mid", audio_seconds)
                    if "modelService" not in case:
                        input_midi = read_midi(paths["input"])
                        row["input_pitch_retention"] = pitch_retention(input_midi["notes"], output["notes"])
                    if case.get("instrument") == "guitar":
                        row["guitar_ledger_estimate"] = guitar_ledger_estimate(output["notes"], (case_dir / "output.ly").read_text())
                    row["meter_output"] = [list(map(str, v)) for v in output["time_signatures"]]
                    row["key_output"] = [list(map(str, v)) for v in output["keys"]]
                    if output["pedal"]:
                        row["pedal_roundtrip"] = {"before": len(output["pedal"]), "exact": False}
                    if output["pedal"] or ("trial" in case and "reference_midi" in paths):
                        row["stage"] = "export-musicxml"
                        begin = time.monotonic()
                        row["xml_export"] = "error"
                        xml = case_dir / "output.musicxml"
                        wait(call("output", {"source": source, "format": "musicxml",
                                             "outputPath": str(xml), "waitMs": 30000}))
                        if not xml.stat().st_size:
                            raise RuntimeError("empty MusicXML export")
                        row["artifact_sha256"][xml.name] = digest(xml)
                        row["xml_export"] = "ok"
                        timings["export-musicxml"] = time.monotonic() - begin
                        if output["pedal"]:
                            row["stage"] = "pedal-roundtrip"
                            begin = time.monotonic()
                            target = case_dir / "roundtrip.mid"
                            check = pedal_roundtrip(xml, target, output["pedal"], converter, call, wait)
                            row["pedal_roundtrip"] = check
                            row["artifact_sha256"][target.name] = digest(target)
                            timings["pedal-roundtrip"] = time.monotonic() - begin
                            if not check["exact"]:
                                raise ValueError(f"CC64 mismatch: {check['first_difference']}")
                    row["status"] = "ok"
                    row["stage"] = "complete"
                except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as exc:
                    row["status"] = "error"
                    row["error_kind"] = "timeout" if isinstance(exc, (TimeoutError, subprocess.TimeoutExpired)) else type(exc).__name__
                    row["error"] = str(exc)
                row["seconds"] = round(time.monotonic()-start, 2)
                print(name, row["status"], row.get("metrics", {}).get("onset_and_duration", {}).get("f1"), row.get("error", ""), flush=True)
                (output_dir / "results.json").write_text(json.dumps({"manifest_sha256": manifest_hash, "metrics_sha256": metrics_hash, "audio_metrics_sha256": digest(PIPELINE / "audio_metrics.py"), "runner_sha256": runner_hash, "backend_helper_sha256": digest(PIPELINE / "backend.py"), "commit": commit, "tracked_diff_sha256": hashlib.sha256(tracked_diff).hexdigest(), "worktree_dirty": dirty, "cli_sha256": binary_hash, "engine_manifest_sha256": digest(engine / "resources.json"), "beat_model_sha256": model_hashes, "duet_model_sha256": duet_hashes, "audio_model_sha256": audio_hashes, "audio_service": audio_service, "musicxml_converter": converter, **scoring_environment, "scoring_environment": scoring_environment, "cases": rows}, indent=2, ensure_ascii=False) + "\n")
                if row.get("error_kind") == "timeout":
                    break
        finally:
            stop_backend(backend, command)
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
    parser.add_argument("--duet-model-dir", type=Path, help="installed DuET revision directory")
    parser.add_argument("--audio-model-dir", type=Path, help="installed transcription revision directory")
    parser.add_argument("--audio-service", choices=("dettato", "mobimml-piano", "muscriptor-small-fp32", "muscriptor-medium-int4", "muscriptor-medium-fp16", "muscriptor-medium-fp8"))
    parser.add_argument("--timeout", type=float, default=600, help="Maximum seconds for each queued or running job")
    parser.add_argument("--pedal-reference", choices=("key-release",), help="Reference MIDI note-offs represent key releases")
    parser.add_argument("--converter", choices=("lilypond", "ossia"), default=DEFAULT_CONVERTER, help="MusicXML converter used by the product import")
    args = parser.parse_args()
    if bool(args.audio_model_dir) != bool(args.audio_service):
        parser.error("--audio-model-dir and --audio-service must be supplied together")
    if args.pedal_reference and not args.audio_service:
        parser.error("--pedal-reference requires an audio service")
    if not 0 < args.timeout < float("inf"):
        parser.error("--timeout must be a positive finite number")
    rows = run_corpus(args.manifest.resolve(), args.data_dir.resolve(), args.output_dir.resolve(), args.cli.resolve(), args.engine.resolve(), args.static.resolve(), args.port, args.beat_model_dir.resolve() if args.beat_model_dir else None, args.duet_model_dir.resolve() if args.duet_model_dir else None, args.audio_model_dir.resolve() if args.audio_model_dir else None, args.audio_service, args.timeout, args.pedal_reference, args.converter)
    print("OSSIA_BENCHMARK_FINISHED", file=sys.stderr, flush=True)
    raise SystemExit(any(row["status"] != "ok" for row in rows))


if __name__ == "__main__":
    main()
