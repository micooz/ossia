"""Compare transcribed notes against performance MIDI in absolute seconds."""

from collections import defaultdict, deque
from fractions import Fraction

import mido

from metrics import Note, counts, match_notes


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
    onset_matches = match_notes(reference, output, False, tolerance)
    duration_matches = match_notes(reference, output, True, tolerance)
    offsets = [float(output[o].start - reference[r].start) for o, r in onset_matches.items()]
    durations = [float(output[o].duration - reference[r].duration) for o, r in onset_matches.items()]
    matched_reference = set(onset_matches.values())
    remaining_ref = [note for i, note in enumerate(reference) if i not in matched_reference]
    remaining_out = [note for i, note in enumerate(output) if i not in onset_matches]
    # These onset-only pairs are ambiguous in polyphony, so they are diagnostic candidates.
    onset_only_ref = [Note(0, note.start, note.duration) for note in remaining_ref]
    onset_only_out = [Note(0, note.start, note.duration) for note in remaining_out]
    onset_only = match_notes(onset_only_ref, onset_only_out, False, tolerance)

    def distribution(values):
        if not values:
            return {"count": 0, "median": None, "p95_absolute": None}
        ordered = sorted(values)
        n = len(ordered)
        median = (ordered[(n - 1) // 2] + ordered[n // 2]) / 2
        absolute = sorted(abs(value) for value in values)
        return {"count": n, "median": median, "p95_absolute": absolute[(95 * n + 99) // 100 - 1]}

    return {
        "onset_tolerance_seconds": float(tolerance),
        "onset": counts(reference, output, False, tolerance),
        "onset_and_duration": counts(reference, output, True, tolerance),
        "diagnostics": {
            "matched_onsets": len(onset_matches),
            "unmatched_reference": len(reference) - len(onset_matches),
            "unmatched_output": len(output) - len(onset_matches),
            "possible_pitch_substitution_pairs": len(onset_only),
            "unpaired_reference_after_substitution_candidates": len(remaining_ref) - len(onset_only),
            "unpaired_output_after_substitution_candidates": len(remaining_out) - len(onset_only),
            "duration_mismatch_for_onset_matches": sum(
                abs(output[o].duration - reference[r].duration) > max(tolerance, reference[r].duration / 5)
                for o, r in onset_matches.items()
            ),
            "matched_onset_and_duration": len(duration_matches),
            "onset_error_seconds": distribution(offsets),
            "duration_error_seconds": distribution(durations),
        },
    }
