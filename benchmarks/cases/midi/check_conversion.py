#!/usr/bin/env python3
"""Check Ossia MIDI notation and MusicXML conversion through import, render and MIDI export."""

import argparse
import json
from pathlib import Path
import subprocess
import tempfile

import mido
from fixtures import create

ROOT = Path(__file__).resolve().parents[3]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--desktop", required=True, type=Path)
    parser.add_argument("--engine-root", required=True, type=Path)
    parser.add_argument("--port", type=int, default=19744)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="ossia-midi-conversion-") as tmp:
        root = Path(tmp)
        cases = {name: path for name, path, _ in create(root / "fixtures")}
        base = [str(args.desktop.resolve(strict=True)), "--home", str(root / "home"),
                "--port", str(args.port), "--engine-root", str(args.engine_root.resolve(strict=True)),
                "--static-dir", str(ROOT / "packages/ui/public")]

        def call(command, data=None):
            process = subprocess.run(base + [command] + ([json.dumps(data)] if data else []),
                                     capture_output=True, text=True, timeout=120, check=True)
            job = json.loads(process.stdout)
            while job.get("state") in ("running", "queued"):
                job = call("job", {"jobId": job["jobId"], "action": "get", "waitMs": 30000, "detail": "full"})
            if job.get("state") == "error":
                raise RuntimeError(job.get("error"))
            return job

        try:
            for name in ("piano-two-staff-pedal", "piano-bass-pedal", "two-instruments-pedal"):
                options = {"path": str(cases[name]), "midiNotation": {"engine": "ossia"},
                           "musicxmlConverter": "ossia", "waitMs": 30000}
                result = call("import", options)["result"]
                token = result["report"]["confirmation"]
                if not token:
                    raise RuntimeError(f"{name}: missing confirmation")
                options["confirmation"] = token
                imported = call("import", options)
                dest = root / f"{name}.mid"
                call("output", {"source": {"kind": "job", "jobId": imported["jobId"]},
                                "format": "midi", "outputPath": str(dest), "waitMs": 30000})
                midi = mido.MidiFile(dest)
                attacks, pedals, programs = [], [], []
                for track in midi.tracks:
                    tick = 0
                    for event in track:
                        tick += event.time
                        if event.type == "note_on" and event.velocity:
                            attacks.append((event.channel, event.note))
                        if event.type == "program_change":
                            programs.append((event.channel, event.program))
                        if event.type == "control_change" and event.control == 64:
                            pedals.append((event.channel, tick / midi.ticks_per_beat, event.value >= 64))
                assert len(attacks) == 2, (name, attacks)
                if name == "piano-two-staff-pedal":
                    pedal_channels = {channel for channel, _ in attacks}
                    assert len(pedal_channels) == 2, attacks
                    assert sorted(pitch for _, pitch in attacks) == [48, 60], attacks
                elif name == "piano-bass-pedal":
                    pedal_channels = {channel for channel, _ in attacks}
                    assert len(pedal_channels) == 1, attacks
                    assert sorted(pitch for _, pitch in attacks) == [48, 50], attacks
                else:
                    flute = next(channel for channel, program in programs if program == 73)
                    pedal_channels = {channel for channel, _ in attacks if channel != flute}
                    assert len({channel for channel, _ in attacks}) == 2, attacks
                    assert all(pitch == 60 for _, pitch in attacks), attacks
                for channel in pedal_channels:
                    assert (channel, 0) in programs, (name, programs)
                    assert [(t, down) for c, t, down in pedals if c == channel] == [(0.5, True), (2.5, False)], (name, pedals)
                assert {channel for channel, _, _ in pedals} == pedal_channels, (name, pedals)
                print(f"{name}: two notes, instrument programs and pedal channels verified")
        finally:
            try:
                call("stop")
            except (subprocess.SubprocessError, OSError, ValueError):
                pass


if __name__ == "__main__":
    main()
