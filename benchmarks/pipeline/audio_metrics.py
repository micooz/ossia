"""Compare transcribed notes against performance MIDI in absolute seconds."""

from collections import defaultdict, deque
from fractions import Fraction

import mido

from metrics import Note, counts


def read_seconds(path, limit=None):
    midi = mido.MidiFile(path)
    if midi.type == 2 or midi.ticks_per_beat <= 0:
        raise ValueError("only MIDI format 0/1 with metrical ticks is supported")
    active = defaultdict(deque)
    notes = []
    now = 0.0
    for event in midi:
        now += event.time
        if event.type == "note_on" and event.velocity:
            active[event.channel, event.note].append(now)
        elif event.type in ("note_off", "note_on"):
            key = (event.channel, event.note)
            if not active[key]:
                raise ValueError("unmatched MIDI note-off")
            start = active[key].popleft()
            end = min(now, limit) if limit is not None else now
            if end > start:
                notes.append(Note(event.note, Fraction(str(start)), Fraction(str(end - start))))
    if any(active.values()):
        raise ValueError("unterminated MIDI notes")
    return notes


def evaluate_seconds(reference, output):
    tolerance = Fraction(1, 20)
    return {
        "onset_tolerance_seconds": float(tolerance),
        "onset": counts(reference, output, False, tolerance),
        "onset_and_duration": counts(reference, output, True, tolerance),
    }
