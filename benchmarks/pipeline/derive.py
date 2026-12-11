"""Documented, deterministic transformations for pinned benchmark inputs."""

import io
import json
import math

import mido


def guitarset_jams(data: bytes) -> bytes:
    """Convert the six per-string note_midi annotations into performance MIDI."""
    source = json.loads(data)
    strings = [a for a in source["annotations"] if a["namespace"] == "note_midi"]
    if len(strings) != 6 or {a["annotation_metadata"]["data_source"] for a in strings} != set("012345"):
        raise ValueError("GuitarSet annotation must contain six note tracks")
    events = []
    for annotation in strings:
        channel = int(annotation["annotation_metadata"]["data_source"])
        for note in annotation["data"]:
            start, duration, pitch = (float(note[key]) for key in ("time", "duration", "value"))
            if not all(map(math.isfinite, (start, duration, pitch))) or start < 0 or duration <= 0:
                raise ValueError("invalid GuitarSet note")
            onset, end, pitch = round(start * 960), round((start + duration) * 960), round(pitch)
            if end <= onset or not 0 <= pitch <= 127:
                raise ValueError("GuitarSet note is outside MIDI range or too short")
            events.extend(((onset, 1, channel, pitch), (end, 0, channel, pitch)))
    midi = mido.MidiFile(type=0, ticks_per_beat=480)
    track = mido.MidiTrack()
    midi.tracks.append(track)
    track.append(mido.MetaMessage("set_tempo", tempo=500000, time=0))
    for channel in range(6):
        track.append(mido.Message("program_change", program=24, channel=channel, time=0))
    previous = 0
    for tick, on, channel, pitch in sorted(events):
        track.append(mido.Message("note_on" if on else "note_off", note=pitch, channel=channel,
                                  velocity=90 if on else 0, time=tick - previous))
        previous = tick
    track.append(mido.MetaMessage("end_of_track", time=0))
    output = io.BytesIO()
    midi.save(file=output)
    return output.getvalue()


def add_program(data: bytes, program: int) -> bytes:
    midi = mido.MidiFile(file=io.BytesIO(data))
    for track in midi.tracks:
        channels = {event.channel for event in track if event.type == "note_on" and event.velocity}
        for channel in sorted(channels):
            track.insert(0, mido.Message("program_change", channel=channel, program=program, time=0))
    output = io.BytesIO()
    midi.save(file=output)
    return output.getvalue()


def urmp_notes(data: bytes, program: int) -> bytes:
    events = []
    for line in data.decode("utf-8").splitlines():
        if not line.strip():
            continue
        start, hz, duration = map(float, line.split())
        if not all(map(math.isfinite, (start, hz, duration))) or start < 0 or hz <= 0 or duration <= 0:
            raise ValueError("invalid URMP note")
        pitch = round(69 + 12*math.log2(hz/440))
        onset, end = round(start*960), round((start+duration)*960)
        if not 0 <= pitch <= 127 or end <= onset:
            raise ValueError("URMP note is outside MIDI range or too short")
        events.extend(((onset, 1, pitch), (end, 0, pitch)))
    midi = mido.MidiFile(type=0, ticks_per_beat=480)
    track = mido.MidiTrack()
    midi.tracks.append(track)
    track.append(mido.MetaMessage("set_tempo", tempo=500000, time=0))
    track.append(mido.Message("program_change", program=program, channel=0, time=0))
    previous = 0
    for tick, on, pitch in sorted(events):
        track.append(mido.Message("note_on" if on else "note_off", note=pitch, velocity=90 if on else 0, channel=0, time=tick-previous))
        previous = tick
    track.append(mido.MetaMessage("end_of_track", time=0))
    output = io.BytesIO()
    midi.save(file=output)
    return output.getvalue()


def score_track(data: bytes, index: int) -> bytes:
    original = mido.MidiFile(file=io.BytesIO(data))
    if original.type != 1 or index <= 0 or index >= len(original.tracks):
        raise ValueError("invalid score track selection")
    output = mido.MidiFile(type=1, ticks_per_beat=original.ticks_per_beat)
    output.tracks.extend([original.tracks[0], original.tracks[index]])
    buffer = io.BytesIO()
    output.save(file=buffer)
    return buffer.getvalue()
