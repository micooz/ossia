#!/usr/bin/env python3
"""Compare note and sustain MIDI events, accounting for audio-end clipping."""
import argparse
from collections import Counter
from pathlib import Path

import mido


def events(path, duration=None):
    elapsed = 0.0
    result = []
    for message in mido.MidiFile(path):
        elapsed += message.time
        if message.type in ("note_on", "note_off"):
            velocity = message.velocity if message.type == "note_on" else 0
            item = ("note", message.note, velocity)
        elif message.type == "control_change" and message.control == 64:
            item = ("pedal", 64, message.value)
        else:
            continue
        end_event = item[0] == "note" and item[2] == 0 or item[0] == "pedal" and item[2] < 64
        if duration is not None and elapsed > duration and end_event:
            tick = int(duration * 768)
        else:
            tick = round(elapsed * 768)
        result.append((tick, *item))
    return Counter(result)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("ours", type=Path)
    p.add_argument("official", type=Path)
    p.add_argument("--duration", type=float, required=True)
    args = p.parse_args()
    ours = events(args.ours)
    official = events(args.official, args.duration)
    print("ours", sum(ours.values()), "official", sum(official.values()))
    print("only ours", list((ours - official).elements()))
    print("only official", list((official - ours).elements()))
    if ours != official:
        raise SystemExit("MIDI event mismatch")


if __name__ == "__main__":
    main()
