"""Measure playback timing relative to the retained audio transcription."""

import argparse
import json
import wave
from fractions import Fraction
from pathlib import Path

from audio_metrics import read_seconds
from metrics import Note, counts
from rescore_audio import digest


TOLERANCE = Fraction(1, 20)


def timing(reference, transcription, playback):
    """Translate playback to the transcription's first onset, without fitting to the reference."""
    def onset(notes):
        return counts(reference, notes, False, TOLERANCE)

    first = {}
    spans = {}
    for name, notes in (("reference", reference), ("transcription", transcription), ("playback", playback)):
        # MIDI parsing emits notes in release order.
        start = min((note.start for note in notes), default=None)
        first[name] = start
        spans[name] = max(note.start for note in notes) - start if notes else None

    shift = shifted = ratio = None
    if transcription and playback:
        shift = first["playback"] - first["transcription"]
        if reference:
            shifted = onset([Note(n.pitch, n.start - shift, n.duration) for n in playback])
        if spans["transcription"] and spans["playback"]:
            ratio = float(spans["playback"] / spans["transcription"])
    return {
        "first_onset_seconds": {k: float(v) if v is not None else None for k, v in first.items()},
        "onset_span_seconds": {k: float(v) if v is not None else None for k, v in spans.items()},
        "playback_minus_transcription_seconds": float(shift) if shift is not None else None,
        "playback_to_transcription_span": ratio,
        "transcription_onset": onset(transcription),
        "playback_onset": onset(playback),
        "shifted_onset": shifted,
    }


def diagnose(run_dir, data_dir):
    """Verify a complete audio cohort and report diagnostics without rewriting run data."""
    manifest = run_dir / "manifest.json"
    results = run_dir / "results.json"
    recorded = json.loads(results.read_text())
    if digest(manifest) != recorded["manifest_sha256"]:
        raise ValueError("manifest SHA-256 mismatch")
    cases = json.loads(manifest.read_text())
    definitions = {case["id"]: case for case in cases}
    ids = [row["id"] for row in recorded["cases"]]
    if len(definitions) != len(cases) or len(ids) != len(cases) or set(ids) != definitions.keys():
        raise ValueError("manifest and results must have identical, unique case IDs")

    rows = []
    for row in recorded["cases"]:
        key = row["id"]
        case = definitions[key]
        if "modelService" not in case:
            raise ValueError(f"not an audio case: {key}")
        result = {"id": key, "status": row["status"], "stage": row.get("stage"),
                  "midiNotation": row.get("midiNotation")}
        rows.append(result)
        if row["status"] != "ok":
            continue
        paths = {}
        for role in ("input", "performance_reference"):
            info = case["files"][role]
            path = data_dir / info["path"]
            if row.get("input_sha256", {}).get(role) != info["sha256"] or digest(path) != info["sha256"]:
                raise ValueError(f"{role} SHA-256 mismatch: {path}")
            paths[role] = path
        for name in ("transcription.mid", "output.mid"):
            path = run_dir / key / name
            if digest(path) != row.get("artifact_sha256", {}).get(name):
                raise ValueError(f"artifact SHA-256 mismatch: {path}")
            paths[name] = path
        with wave.open(str(paths["input"]), "rb") as wav:
            duration = wav.getnframes() / wav.getframerate()
        result.update(timing(read_seconds(paths["performance_reference"], duration),
                             read_seconds(paths["transcription.mid"]), read_seconds(paths["output.mid"])))
        for field, metric in (("transcription_onset", "transcription_metrics"),
                              ("playback_onset", "playback_performance_metrics")):
            if result[field] != row.get(metric, {}).get("onset"):
                raise ValueError(f"recorded {field} differs from recomputed onset counts: {key}")
    return {"results_sha256": digest(results), "manifest_sha256": recorded["manifest_sha256"],
            "onset_tolerance_seconds": float(TOLERANCE), "cases": rows}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("data-dir", "run-dir", "output"):
        parser.add_argument(f"--{arg}", required=True, type=Path)
    args = parser.parse_args()
    report = diagnose(args.run_dir, args.data_dir)
    with args.output.open("x", encoding="utf-8") as output:
        json.dump(report, output, indent=2, ensure_ascii=False)
        output.write("\n")


if __name__ == "__main__":
    main()
