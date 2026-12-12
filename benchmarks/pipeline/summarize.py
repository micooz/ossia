"""Publish compact, replaceable summaries of completed corpus runs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile


def summarize(path, manifest_path):
    raw = json.loads(path.read_text())
    cases = raw["cases"]
    fields = ("manifest_sha256", "metrics_sha256", "audio_metrics_sha256", "runner_sha256", "backend_helper_sha256",
              "commit", "tracked_diff_sha256", "worktree_dirty", "cli_sha256", "engine_manifest_sha256",
              "beat_model_sha256", "duet_model_sha256", "audio_model_sha256", "audio_service", "musicxml_converter",
              "platform", "machine", "python", "mido", "scoring_environment")
    result = {key: raw[key] for key in fields if key in raw}
    if isinstance(raw.get("rescoring"), dict):
        scoring = raw["rescoring"]
        result["rescoring"] = {"script_sha256": scoring.get("script_sha256"), "artifacts": []}
        for check in scoring.get("artifacts", []):
            artifacts = {name: {key: info[key] for key in ("sha256", "original_hash_recorded") if key in info}
                         for name, info in check.get("artifacts", {}).items()
                         if name in ("output.ly", "output.pdf", "output.mid", "transcription.mid")}
            result["rescoring"]["artifacts"].append({"id": check["id"], "artifacts": artifacts})
    manifest_bytes = manifest_path.read_bytes()
    if hashlib.sha256(manifest_bytes).hexdigest() != result["manifest_sha256"]:
        raise ValueError("manifest does not match the run")
    manifest = json.loads(manifest_bytes)
    if [case["id"] for case in cases] != [case["id"] for case in manifest]:
        raise ValueError("run is incomplete or does not match the manifest")
    result["cases"] = []
    for case, definition in zip(cases, manifest):
        fields = ("id", "group", "split", "status", "stage", "error_kind", "seconds", "input_sha256", "musicxmlConverter", "metrics", "transcription_metrics",
                  "playback_performance_metrics", "pedal_reference_policy", "transcription_pedal_metrics", "playback_pedal_metrics", "author_frame_reference_sha256", "author_frame_metrics", "notation_complexity", "input_pitch_retention",
                  "guitar_ledger_estimate", "zero_duration_notes_excluded", "meter_reference",
                  "meter_output", "key_reference", "key_output", "artifact_sha256")
        row = {key: case[key] for key in fields if key in case}
        row["error_present"] = bool(case.get("error"))
        report = case.get("report") or {}
        row["report"] = {key: report[key] for key in ("status", "measures", "voices", "noteEvents", "musicxmlConverter",
                         "modelsUsed", "midiNotation", "engineBuildId", "audioSourceFormat") if key in report}
        if isinstance(report.get("audioModel"), dict):
            model = report["audioModel"]
            row["report"]["audioModel"] = {key: model[key] for key in ("model", "variant", "instruments", "revision", "runtime", "adapterVersion") if key in model}
        row["report"]["loss_count"] = len(report.get("losses") or [])
        row["report"]["blocking_count"] = len(report.get("blocking") or [])
        row["report"]["playback_error"] = bool(report.get("playbackError"))
        row.update({key: definition[key] for key in ("split", "modelService", "audioOptions", "performer", "playing_style") if key in definition})
        row["files"] = {role: {"sha256": info["sha256"]} for role, info in definition.get("files", {}).items()}
        row["midiNotation"] = definition.get("midiNotation", {"engine": "ossia", "beatSource": "midi"})
        row["exports_sha256"] = {}
        row["export_integrity"] = {}
        for filename in ("output.ly", "output.pdf", "output.mid", "transcription.mid"):
            export = path.parent / case["id"] / filename
            expected = case.get("artifact_sha256", {}).get(filename)
            if export.is_file():
                actual = hashlib.sha256(export.read_bytes()).hexdigest()
                if expected and expected != actual:
                    raise ValueError(f"artifact SHA-256 mismatch: {export}")
                row["exports_sha256"][filename] = actual
                row["export_integrity"][filename] = "verified" if expected else "unverified"
            elif expected:
                raise ValueError(f"recorded artifact missing: {export}")
        result["cases"].append(row)
    result["totals"] = {
        "cases": len(cases),
        "ok": sum(case["status"] == "ok" for case in cases),
        "error": sum(case["status"] == "error" for case in cases),
    }
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", nargs=3, action="append", required=True, metavar=("LABEL", "RESULTS", "MANIFEST"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if len({label for label, _, _ in args.run}) != len(args.run):
        parser.error("run labels must be unique")
    output = {"schema_version": 1, "runs": [
        {"label": label, **summarize(Path(path), Path(manifest))} for label, path, manifest in args.run
    ]}
    contents = json.dumps(output, indent=2, ensure_ascii=False) + "\n"
    name = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=args.output.parent, delete=False) as stream:
            name = stream.name
            stream.write(contents)
        os.replace(name, args.output)
    finally:
        if name and os.path.exists(name):
            os.unlink(name)


if __name__ == "__main__":
    main()
