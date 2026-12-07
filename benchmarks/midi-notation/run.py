#!/usr/bin/env python3
"""Compare Ossia MIDI notation and midi2ly through the product CLI."""

import argparse
import bisect
from collections import Counter, defaultdict, deque
from fractions import Fraction
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

import mido
from fixtures import create

ROOT = Path(__file__).resolve().parents[2]
PROBE = ROOT / "packages/ossia-engine/src/musicxml"
REVISION = "9279159bf762d06d5155e609c7b69d9cbc24c0ee"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def midi_events(path):
    midi = mido.MidiFile(path)
    if midi.type == 2 or midi.ticks_per_beat <= 0:
        raise ValueError("comparison requires format 0/1 and ticks per quarter")
    notes, controls = [], []
    for track in midi.tracks:
        pending = defaultdict(deque)
        tick = 0
        for message in track:
            tick += message.time
            if message.type == "control_change" and message.control == 64:
                controls.append([tick / midi.ticks_per_beat, message.channel, message.value])
            if message.type == "note_on" and message.velocity:
                pending[message.channel, message.note].append(tick)
            elif message.type in ("note_on", "note_off"):
                queue = pending[message.channel, message.note]
                if queue:
                    start = queue.popleft()
                    if tick > start:
                        notes.append((message.note, start / midi.ticks_per_beat, (tick - start) / midi.ticks_per_beat))
    return notes, controls


def notation_events(path):
    tied, notes = set(), []
    steps = [0, 2, 4, 5, 7, 9, 11]
    for line in path.read_text().splitlines():
        event = json.loads(line)
        if event[0] == "reject":
            raise ValueError(f"probe rejected notation: {event}")
        if event[0] not in ("note", "tied-head") or Fraction(*event[2][1]):
            continue
        kind, cid, moment, _, payload = event
        index, octave, alter = payload[0]
        pitch = 12 * (octave + 1) + steps[index] + Fraction(*alter)
        if pitch.denominator != 1:
            raise ValueError("microtonal pitches are not supported by this audit")
        start = 4 * Fraction(*moment[0])
        voice = cid
        key = (voice, int(pitch), start)
        if kind == "tied-head":
            tied.add(key)
        else:
            notes.append((voice, int(pitch), start, 4 * Fraction(*payload[1][0])))
    notes.sort(key=lambda n: (n[2], n[1], n[0]))
    chains, out = {}, []
    for voice, pitch, start, length in notes:
        key = (voice, pitch, start)
        if key in chains:
            idx = chains.pop(key)
            out[idx] = (pitch, out[idx][1], start + length - out[idx][1])
        else:
            idx = len(out)
            out.append((pitch, start, length))
        if key in tied:
            chains[voice, pitch, start + length] = idx
    return [(pitch, float(start), float(length)) for pitch, start, length in out]


def match(reference, observed, duration):
    """Maximum bipartite matching within 1/8 quarter; duration tolerance 20%."""
    groups = defaultdict(list)
    for index, (pitch, start, length) in enumerate(observed):
        groups[pitch].append((start, length, index))
    for values in groups.values():
        values.sort()
    edges = []
    for pitch, start, length in reference:
        values = groups[pitch]
        first = bisect.bisect_left(values, (start - .125, -1, -1))
        candidates = []
        for time_, length_, index in values[first:]:
            if time_ > start + .125:
                break
            if not duration or abs(length_ - length) <= max(.125, .2 * length):
                candidates.append(index)
        edges.append(candidates)
    assigned = {}

    def visit(i, seen):
        for j in edges[i]:
            if j in seen:
                continue
            seen.add(j)
            if j not in assigned or visit(assigned[j], seen):
                assigned[j] = i
                return True
        return False

    for i in range(len(reference)):
        visit(i, set())
    count = len(assigned)
    return {"matched": count, "reference": len(reference), "output": len(observed),
            "f1": round(2 * count / (len(reference) + len(observed)), 4) if reference or observed else 1.0}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--desktop", required=True, type=Path)
    parser.add_argument("--engine-root", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path, help="New or empty output directory")
    parser.add_argument("--port", type=int, default=19674)
    parser.add_argument("--beat-model-dir", type=Path, help="Directory containing logmel.onnx and beat_this_final0.onnx")
    parser.add_argument("--beat-revision", default=REVISION, help="Installed Beat This! model revision")
    parser.add_argument("--only-external", action="store_true", help="Skip generated fixtures")
    parser.add_argument("--mode", action="append", choices=("midi2ly", "ossia-grid", "ossia-beat"),
                        help="Run only the selected mode; may be repeated")
    parser.add_argument("--ossia-options", default="{}", help="JSON object of MIDI notation options applied to Ossia modes")
    parser.add_argument("--case", action="append", nargs=3, default=[], metavar=("NAME", "MIDI", "REFERENCE"),
                        help="Additional input and reference MIDI; use '-' if reference is unavailable")
    args = parser.parse_args()
    try:
        options = json.loads(args.ossia_options)
        if not isinstance(options, dict) or "engine" in options:
            raise ValueError("expected an object without engine")
    except (ValueError, json.JSONDecodeError) as error:
        parser.error(f"invalid --ossia-options: {error}")
    if not re.fullmatch(r"[0-9a-f]{40}", args.beat_revision):
        parser.error("beat revision must be a 40-character lowercase hexadecimal identifier")
    desktop, engine = args.desktop.resolve(strict=True), args.engine_root.resolve(strict=True)
    out = args.output.resolve()
    if out.exists() and any(out.iterdir()):
        parser.error("output directory must be empty")
    out.mkdir(parents=True, exist_ok=True)
    cases = [] if args.only_external else create(out / "fixtures")
    for name, midi, reference in args.case:
        if not re.fullmatch(r"[a-zA-Z0-9_-]+", name) or any(name == case[0] for case in cases):
            parser.error(f"invalid or duplicate case name: {name}")
        cases.append((name, Path(midi).resolve(strict=True), None if reference == "-" else Path(reference).resolve(strict=True)))
    if not cases:
        parser.error("at least one case is required")
    modes = args.mode or (["midi2ly", "ossia-grid"] + (["ossia-beat"] if args.beat_model_dir else []))
    if len(modes) != len(set(modes)):
        parser.error("modes must not be repeated")
    if "ossia-beat" in modes and not args.beat_model_dir:
        parser.error("ossia-beat requires --beat-model-dir")
    if options.get("beatSource") == "beat-this" and "ossia-grid" in modes:
        parser.error("beatSource beat-this requires ossia-beat mode")
    if options.get("beatSource") == "midi" and "ossia-beat" in modes:
        parser.error("beatSource midi requires ossia-grid mode")
    rows = []
    with tempfile.TemporaryDirectory(prefix="ossia-midi-benchmark-") as tmp:
        tmp = Path(tmp)
        for mode in modes:
            home = tmp / mode
            home.mkdir()
            (home / "preferences.json").write_text(json.dumps({"schemaVersion": 1, "theme": "system", "trayClickAction": "window", "beatThisEnabled": mode == "ossia-beat"}))
            if mode == "ossia-beat":
                model_dir = home / "models/audio/beat-this" / args.beat_revision
                model_dir.mkdir(parents=True)
                for name in ("logmel.onnx", "beat_this_final0.onnx"):
                    shutil.copyfile(args.beat_model_dir.resolve(strict=True) / name, model_dir / name)
            base = [str(desktop), "--home", str(home), "--port", str(args.port), "--engine-root", str(engine), "--static-dir", str(ROOT / "packages/ui/public")]

            def call(command, payload=None):
                result = subprocess.run(base + [command] + ([json.dumps(payload)] if payload is not None else []),
                                        capture_output=True, text=True, timeout=120)
                if result.returncode:
                    raise ValueError(f"{command} exited {result.returncode}: {result.stderr.strip()} {result.stdout.strip()}")
                response = json.loads(result.stdout)
                return response.get("job", response)

            try:
                for name, midi, reference in cases:
                    dest = out / name / mode
                    dest.mkdir(parents=True)
                    source_notes, controls = midi_events(midi)
                    row = {"case": name, "mode": mode, "input_sha256": digest(midi), "input_notes": len(source_notes),
                           "input_pedal": controls, "reference_sha256": digest(reference) if reference else None}
                    rows.append(row)
                    started = time.monotonic()
                    try:
                        notation = {"engine": "midi2ly"} if mode == "midi2ly" else {"engine": "ossia", **options}
                        row["midi_notation"] = notation
                        job = call("convert", {"path": str(midi), "midiNotation": notation, "includeSource": True, "waitMs": 30000})
                        while job.get("state") in ("queued", "running"):
                            job = call("job", {"jobId": job["jobId"], "action": "get", "waitMs": 30000, "detail": "full"})
                        (dest / "report.json").write_text(json.dumps(job, indent=2, ensure_ascii=False) + "\n")
                        result = job.get("result") or {}
                        row.update(state=job.get("state"), status=result.get("status"), error=job.get("error"),
                                   losses=result.get("losses"), playback_error=result.get("playbackError"))
                        losses = result.get("losses", [])
                        if mode == "ossia-beat" and any("Beat detection unavailable" in loss for loss in losses) and not any("short input" in loss for loss in losses):
                            row["harness_error"] = "Beat This! was not activated; check model files and build features"
                        source = result.get("source")
                        if source:
                            (dest / "score.ly").write_text(source)
                            for file in ("extract.ily", "tablature.ily"):
                                shutil.copyfile(PROBE / file, dest / file)
                            (dest / "probe.ly").write_text('\\version "2.26.0"\n\\include "extract.ily"\n\\include "score.ly"\n')
                            p = subprocess.run([str(engine / "bin/lilypond"), "-dno-print-pages", "probe.ly"], cwd=dest, capture_output=True, text=True, timeout=180)
                            (dest / "probe.log").write_text(p.stderr)
                            row.update(probe_exit=p.returncode, probe_warnings=p.stderr.lower().count("warning:"),
                                       source_pedal_on=source.count("\\sustainOn"), source_pedal_off=source.count("\\sustainOff"),
                                       time_signatures=re.findall(r"\\time\s+(\d+/\d+)", source))
                            if p.returncode == 0 and (dest / "notation.jsonl").exists():
                                observed = notation_events(dest / "notation.jsonl")
                                row["output_notes"] = len(observed)
                                row["pitch_missing"] = sum((Counter(n[0] for n in source_notes) - Counter(n[0] for n in observed)).values())
                                row["pitch_extra"] = sum((Counter(n[0] for n in observed) - Counter(n[0] for n in source_notes)).values())
                                if reference:
                                    ref, _ = midi_events(reference)
                                    row["onset"] = match(ref, observed, False)
                                    row["onset_duration"] = match(ref, observed, True)
                            playback = subprocess.run([str(engine / "bin/lilypond"), "-dno-print-pages", "-o", "playback", "score.ly"], cwd=dest, capture_output=True, text=True, timeout=180)
                            (dest / "playback.log").write_text(playback.stderr)
                            row["playback_compile_exit"] = playback.returncode
                            midi_output = dest / "playback.midi"
                            if midi_output.exists():
                                playback_notes, playback_pedal = midi_events(midi_output)
                                row["playback_notes"] = len(playback_notes)
                                row["playback_pedal"] = playback_pedal
                    except (subprocess.SubprocessError, OSError, ValueError, KeyError) as error:
                        row["harness_error"] = str(error)
                    row["seconds"] = round(time.monotonic() - started, 2)
                    print(name, mode, row.get("state"), row.get("status"), "notes", row.get("output_notes"), "joint", row.get("onset_duration", {}).get("f1"), flush=True)
            finally:
                try:
                    call("stop")
                except (subprocess.SubprocessError, OSError, ValueError):
                    pass
    result = {"desktop_sha256": digest(desktop), "beat_model_sha256": {name: digest(args.beat_model_dir / name) for name in ("logmel.onnx", "beat_this_final0.onnx")} if args.beat_model_dir else None, "rows": rows}
    (out / "results.json").write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    if any("harness_error" in row for row in rows):
        sys.exit(1)


if __name__ == "__main__":
    main()
