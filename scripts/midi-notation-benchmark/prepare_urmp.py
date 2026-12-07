"""Build performance MIDI from URMP note annotations and select score tracks."""

from pathlib import Path
import hashlib
import json
import math
import sys

import mido


CASES = [
    ("flute", "08_Spring_fl_vn", "Notes_1_fl_08_Spring.txt", "Sco_08_Spring_fl_vn.mid", 1, 73),
    ("violin", "08_Spring_fl_vn", "Notes_2_vn_08_Spring.txt", "Sco_08_Spring_fl_vn.mid", 2, 40),
    ("cello", "01_Jupiter_vn_vc", "Notes_2_vc_01_Jupiter.txt", "Sco_01_Jupiter_vn_vc.mid", 2, 42),
]


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: prepare_urmp.py SOURCE OUTPUT")
    root, out = map(Path, sys.argv[1:])
    out.mkdir(parents=True, exist_ok=True)
    manifest = []
    for name, folder, annotation, score, track_index, program in CASES:
        source, dest = root / folder, out / name
        dest.mkdir(exist_ok=True)
        notes, events = [], []
        for line in (source / annotation).read_text().splitlines():
            if not line.strip():
                continue
            start, hz, duration = map(float, line.split())
            if hz <= 0:
                raise ValueError((name, line))
            pitch = round(69 + 12 * math.log2(hz / 440))
            onset, end = round(start * 960), round((start + duration) * 960)
            if end <= onset or not 0 <= pitch <= 127:
                raise ValueError((name, line))
            notes.append([start, start + duration, pitch, hz])
            events.extend([(onset, 1, pitch), (end, 0, pitch)])

        midi = mido.MidiFile(type=0, ticks_per_beat=480)
        track = mido.MidiTrack()
        midi.tracks.append(track)
        track.append(mido.MetaMessage("set_tempo", tempo=500000, time=0))
        track.append(mido.Message("program_change", program=program, channel=0, time=0))
        previous = 0
        for tick, on, pitch in sorted(events):
            track.append(mido.Message("note_on" if on else "note_off", note=pitch,
                                      velocity=90 if on else 0, channel=0, time=tick - previous))
            previous = tick
        track.append(mido.MetaMessage("end_of_track", time=0))
        midi.save(dest / "performance.mid")

        original = mido.MidiFile(source / score)
        reference = mido.MidiFile(type=1, ticks_per_beat=original.ticks_per_beat)
        reference.tracks.extend([original.tracks[0], original.tracks[track_index]])
        reference.save(dest / "reference.mid")
        (dest / "annotations.json").write_text(json.dumps(notes, indent=2))
        files = [source / annotation, source / score, dest / "performance.mid", dest / "reference.mid"]
        hashes = {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in files}
        manifest.append({"name": name, "folder": folder, "annotation": annotation, "score": score,
                         "reference_track": track_index, "notes": len(notes), "program": program,
                         "hashes": hashes})
        print(name, "notes", len(notes), "input_first_sec", notes[0][0], flush=True)
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")


if __name__ == "__main__":
    main()
