"""Generate small original MIDI fixtures from the pinned scenario definitions."""

import json
from pathlib import Path

import mido


CASES = Path(__file__).with_name("generated-fixtures.json")


def create(directory):
    directory.mkdir(parents=True, exist_ok=True)
    cases = json.loads(CASES.read_text())
    for case in cases:
        midi = mido.MidiFile(type=1, ticks_per_beat=480)
        conductor = mido.MidiTrack()
        conductor.append(mido.MetaMessage("set_tempo", tempo=500000))
        previous = 0
        for tick, numerator, denominator in case["time_signatures"]:
            conductor.append(mido.MetaMessage("time_signature", numerator=numerator, denominator=denominator, time=tick - previous))
            previous = tick
        midi.tracks.append(conductor)
        for definition in case["tracks"]:
            channel = definition["channel"]
            track = mido.MidiTrack()
            track.append(mido.Message("program_change", channel=channel, program=definition["program"]))
            events = []
            for pitch, start, duration in definition["notes"]:
                events.extend([(start, 1, mido.Message("note_on", channel=channel, note=pitch, velocity=90)),
                               (start + duration, 0, mido.Message("note_off", channel=channel, note=pitch, velocity=0))])
            for tick, control, value in definition["controls"]:
                events.append((tick, 0, mido.Message("control_change", channel=channel, control=control, value=value)))
            previous = 0
            for tick, _, message in sorted(events, key=lambda event: (event[0], event[1])):
                track.append(message.copy(time=tick - previous))
                previous = tick
            midi.tracks.append(track)
        midi.save(directory / f"{case['id']}.mid")
    return [(case["id"], directory / f"{case['id']}.mid", directory / f"{case['id']}.mid") for case in cases]
