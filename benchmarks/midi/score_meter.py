"""Compare initial score MIDI meter with fixed dataset meter annotations."""

import argparse
from fractions import Fraction
import json
from pathlib import Path
import wave

import mido

from beat_quality import digest, match, reference_beats


def annotated_meter(path):
    data = json.loads(path.read_text())
    beats = [a for a in data["annotations"] if a["namespace"] == "beat_position"]
    if len(beats) != 1 or not beats[0]["data"]:
        raise ValueError("expected beat-position annotations")
    meters = {(event["value"]["num_beats"], event["value"]["beat_units"]) for event in beats[0]["data"]}
    if len(meters) != 1:
        raise ValueError("reference has changing or ambiguous meter")
    numerator, denominator = next(iter(meters))
    if not isinstance(numerator, int) or not isinstance(denominator, int) or numerator <= 0 or denominator <= 0:
        raise ValueError("invalid reference meter")
    return [numerator, denominator]


def initial_meter(path):
    midi = mido.MidiFile(path)
    if midi.type == 2 or midi.ticks_per_beat <= 0:
        raise ValueError("unsupported MIDI format")
    initial, later = set(), []
    for track in midi.tracks:
        tick = 0
        for event in track:
            tick += event.time
            if event.type == "time_signature":
                meter = (event.numerator, event.denominator)
                if tick == 0:
                    initial.add(meter)
                else:
                    later.append((tick, *meter))
    if len(initial) != 1:
        raise ValueError("initial output meter absent or conflicting")
    return list(next(iter(initial))), sorted(set(later)), midi.ticks_per_beat


def barlines(path, source, duration):
    """Measure full-bar MIDI grid in seconds when no pickup or repeat is present."""
    if "\\partial" in source or "Timing.measurePosition" in source or "\\repeat" in source:
        raise ValueError("pickup or repeat requires explicit score alignment")
    meter, changes, ticks_per_beat = initial_meter(path)
    if any([num, den] != meter for _, num, den in changes):
        raise ValueError("changing meter requires explicit score alignment")
    midi = mido.MidiFile(path)
    duration = min(duration, midi.length)
    tempos = {}
    for track in midi.tracks:
        tick = 0
        for event in track:
            tick += event.time
            if event.type == "set_tempo":
                if event.tempo <= 0:
                    raise ValueError("invalid MIDI tempo")
                if tick in tempos and tempos[tick] != event.tempo:
                    raise ValueError("conflicting MIDI tempos")
                tempos[tick] = event.tempo
    tempos.setdefault(0, 500000)
    segments = sorted(tempos.items())
    bar_ticks = Fraction(ticks_per_beat * meter[0] * 4, meter[1])
    if bar_ticks.denominator != 1 or bar_ticks <= 0:
        raise ValueError("bar length does not map to MIDI ticks")
    grid = []
    tick = segment_index = 0
    elapsed = 0.0
    current_tick, current_tempo = segments[0]
    while elapsed <= duration:
        target = tick
        while segment_index + 1 < len(segments) and segments[segment_index + 1][0] <= target:
            next_tick, next_tempo = segments[segment_index + 1]
            elapsed += (next_tick - current_tick) * current_tempo / (ticks_per_beat * 1_000_000)
            current_tick, current_tempo = next_tick, next_tempo
            segment_index += 1
        at_target = elapsed + (target - current_tick) * current_tempo / (ticks_per_beat * 1_000_000)
        if at_target > duration:
            break
        grid.append(at_target)
        tick += int(bar_ticks)
    return grid


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("manifest", "data-dir", "run-dir", "output"):
        parser.add_argument(f"--{arg}", type=Path, required=True)
    args = parser.parse_args()
    manifest = json.loads(args.manifest.read_text())
    recorded = json.loads((args.run_dir / "results.json").read_text())
    if digest(args.manifest) != recorded["manifest_sha256"]:
        raise ValueError("manifest differs from run")
    if [c["id"] for c in manifest] != [c["id"] for c in recorded["cases"]]:
        raise ValueError("run is incomplete or reordered")
    rows = []
    for case, result in zip(manifest, recorded["cases"]):
        row = {"id": case["id"], "route_status": result["status"]}
        rows.append(row)
        if result["status"] != "ok":
            row["status"] = "unavailable"
            continue
        if "beat-this" not in (result.get("report", {}).get("modelsUsed") or []):
            row["status"] = "beat-model-not-observed"
            continue
        annotation = (args.data_dir / case["files"]["annotations"]["path"]).resolve()
        expected = case["files"]["annotations"]["sha256"]
        if (not annotation.is_relative_to(args.data_dir.resolve()) or digest(annotation) != expected
                or result.get("input_sha256", {}).get("annotations") != expected):
            raise ValueError(f"annotation mismatch: {case['id']}")
        artifact = args.run_dir / case["id"] / "output.mid"
        if digest(artifact) != result.get("artifact_sha256", {}).get("output.mid"):
            raise ValueError(f"playback artifact mismatch: {case['id']}")
        source = args.run_dir / case["id"] / "output.ly"
        if digest(source) != result.get("artifact_sha256", {}).get("output.ly"):
            raise ValueError(f"source artifact mismatch: {case['id']}")
        audio = (args.data_dir / case["files"]["input"]["path"]).resolve()
        expected_audio = case["files"]["input"]["sha256"]
        if (not audio.is_relative_to(args.data_dir.resolve()) or digest(audio) != expected_audio
                or result.get("input_sha256", {}).get("input") != expected_audio):
            raise ValueError(f"audio input mismatch: {case['id']}")
        try:
            reference = annotated_meter(annotation)
            output, later, ticks_per_beat = initial_meter(artifact)
            row.update(status="ok", reference=reference, output=output, matches=reference == output,
                       later_output_changes=later, output_ticks_per_beat=ticks_per_beat,
                       artifact_sha256=digest(artifact), source_sha256=digest(source))
            with wave.open(str(audio), "rb") as wav:
                duration = wav.getnframes() / wav.getframerate()
            _, reference_downbeats = reference_beats(annotation, duration)
            try:
                grid = barlines(artifact, source.read_text(), duration)
                row["barlines"] = {"status": "ok", "tolerance_seconds": 0.07,
                                   **match(reference_downbeats, grid)}
            except (ValueError, OSError) as error:
                row["barlines"] = {"status": "unavailable", "reason": str(error)}
        except (ValueError, KeyError, OSError) as error:
            row.update(status="unavailable", reason=str(error))
    report = {"scope": "initial MIDI meter and conservative playback MIDI barline grid proxy, capped by MIDI and audio duration; pickup, repeat and changing meter excluded",
              "manifest_sha256": digest(args.manifest), "runner_sha256": recorded.get("runner_sha256"),
              "cli_sha256": recorded.get("cli_sha256"), "scorer_sha256": digest(Path(__file__)), "cases": rows}
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(report, stream, indent=2, ensure_ascii=False)
        stream.write("\n")


if __name__ == "__main__":
    main()
