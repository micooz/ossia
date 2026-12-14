"""Compare transcribed notes against performance MIDI in absolute seconds."""

from collections import defaultdict, deque
from bisect import bisect_right
import csv
from fractions import Fraction
from statistics import median

import mido

from metrics import Note, counts, drum_metrics, match_notes


def read_seconds(path, limit=None):
    midi = mido.MidiFile(path)
    if midi.type == 2 or midi.ticks_per_beat <= 0:
        raise ValueError("only MIDI format 0/1 with metrical ticks is supported")
    active = defaultdict(deque)
    notes = []
    now = 0.0
    for event in midi:
        now += event.time
        if getattr(event, "channel", None) == 9:
            if event.type == "note_on" and event.velocity and (limit is None or now < limit):
                notes.append(Note(event.note, Fraction(str(now)), Fraction(0), drum=True))
            continue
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


def read_performance(path, limit=None):
    """Return key releases and a CC64-based binary sustain approximation in seconds."""
    midi = mido.MidiFile(path)
    if midi.type == 2 or midi.ticks_per_beat <= 0:
        raise ValueError("only MIDI format 0/1 with metrical ticks is supported")
    active = defaultdict(deque)
    notes, controls, onsets = [], defaultdict(list), defaultdict(list)
    now = 0.0
    unsupported = set()
    overlapping = 0
    for index, event in enumerate(midi):
        now += event.time
        if getattr(event, "channel", None) == 9:
            continue
        if event.type == "control_change" and (limit is None or now <= limit):
            if event.control == 64:
                controls[event.channel].append((now, index, event.value >= 64))
            elif event.control in (120, 121, 123):
                unsupported.add(event.control)
        elif event.type == "note_on" and event.velocity:
            if (limit is None or now < limit) and active[event.channel, event.note]:
                overlapping += 1
            active[event.channel, event.note].append(now)
            onsets[event.channel, event.note].append(now)
        elif event.type in ("note_off", "note_on"):
            key = (event.channel, event.note)
            if not active[key]:
                raise ValueError("unmatched MIDI note-off")
            start = active[key].popleft()
            end = min(now, limit) if limit is not None else now
            if end > start:
                notes.append((event.channel, event.note, start, end, index))
    if any(active.values()):
        raise ValueError("unterminated MIDI notes")
    keys, extended = [], []
    count = clipped = 0
    for channel, pitch, start, end, end_index in notes:
        key_start = Fraction(str(start))
        key_end = Fraction(str(end))
        keys.append(Note(pitch, key_start, key_end - key_start))
        points = controls[channel]
        pos = bisect_right(points, (end, end_index, True)) - 1
        if pos >= 0 and points[pos][2]:
            release = next((time for time, _, down in points[pos + 1:] if not down), None)
            next_index = bisect_right(onsets[channel, pitch], start)
            reattack = onsets[channel, pitch][next_index] if next_index < len(onsets[channel, pitch]) else None
            boundary = limit if limit is not None else now
            stop = min(value for value in (release, reattack, boundary) if value is not None)
            if stop > end:
                end = stop
                count += 1
                if (release is None or release > boundary) and (reattack is None or reattack > boundary):
                    clipped += 1
        sounding_end = Fraction(str(end))
        extended.append(Note(pitch, key_start, sounding_end - key_start))
    return {"keys": keys, "pedal_extended": extended,
            "pedal": {"cc64_present": any(controls.values()), "threshold": 64,
                      "extended_notes": count, "open_at_boundary_notes": clipped,
                      "unsupported_channel_controls": sorted(unsupported), "overlapping_same_pitch": overlapping}}


def evaluate_pedal(reference_path, output_path, limit):
    """Compare a key-release reference using binary CC64 extension; retain both policies."""
    reference = read_performance(reference_path, limit)
    output = read_performance(output_path, limit)
    result = {"reference": reference["pedal"], "output": output["pedal"],
              "reference_policy": "key-release", "cc64_threshold": 64}
    if reference["pedal"]["unsupported_channel_controls"] or output["pedal"]["unsupported_channel_controls"]:
        return {**result, "status": "unsupported-channel-controls"}
    if reference["pedal"]["overlapping_same_pitch"] or output["pedal"]["overlapping_same_pitch"]:
        return {**result, "status": "ambiguous-overlapping-same-pitch"}
    if not reference["pedal"]["cc64_present"]:
        return {**result, "status": "reference-cc64-unavailable"}
    return {**result, "status": "ok",
            "reference_pedal_output_raw": evaluate_seconds(reference["pedal_extended"], output["keys"]),
            "both_pedal_extended": evaluate_seconds(reference["pedal_extended"], output["pedal_extended"])}


def read_pianovam_labels(path, limit):
    """Read author-provided key and pedal-extended note offsets in seconds."""
    keys, frames = [], []
    with path.open(newline="", encoding="utf-8") as stream:
        reader = csv.DictReader(stream, delimiter="\t")
        for row in reader:
            start = Fraction(row["# onset"])
            key_end = Fraction(row["key_offset"])
            frame_end = Fraction(row["frame_offset"])
            pitch = int(row["note"])
            if start < 0 or key_end < start or frame_end < key_end or not 0 <= pitch <= 127:
                raise ValueError("invalid PianoVAM note label")
            end = Fraction(str(limit))
            if start >= end:
                continue
            if min(key_end, end) > start:
                keys.append(Note(pitch, start, min(key_end, end) - start))
            if min(frame_end, end) > start:
                frames.append(Note(pitch, start, min(frame_end, end) - start))
    return keys, frames


def evaluate_pianovam_labels(labels_path, reference_path, output_path, limit):
    """Score author frame labels only when key labels match the reference MIDI."""
    keys, frames = read_pianovam_labels(labels_path, limit)
    reference = read_performance(reference_path, limit)
    output = read_performance(output_path, limit)
    def ordered(notes):
        return sorted((note.pitch, float(note.start), float(note.start + note.duration)) for note in notes)
    a, b = ordered(keys), ordered(reference["keys"])
    if len(a) != len(b) or any(x[0] != y[0] or abs(x[1] - y[1]) > 0.000002 or abs(x[2] - y[2]) > 0.000002 for x, y in zip(a, b)):
        return {"status": "key-labels-mismatch-reference-midi"}
    result = {"status": "ok", "label_count": len(frames),
              "author_frame_output_raw": evaluate_seconds(frames, output["keys"])}
    pedal = reference["pedal"]
    if pedal["cc64_present"] and not pedal["unsupported_channel_controls"] and not pedal["overlapping_same_pitch"]:
        result["author_frame_binary_reference"] = evaluate_seconds(frames, reference["pedal_extended"])
    return result


def notation_timing(reference, output):
    """Measure the notation stage against its input on the original playback clock."""
    reference = [n for n in reference if not n.drum]
    output = [n for n in output if not n.drum]
    if not reference or not output:
        return {}
    tolerance = Fraction(1, 20)
    first, last = min(n.start for n in reference), max(n.start for n in reference)
    start, end = min(n.start for n in output), max(n.start for n in output)
    result = {
        "first_delta_seconds": float(start - first),
        "span_delta_seconds": float((end - start) - (last - first)),
        "span_ratio": float((end - start) / (last - first)) if first < last else None,
        "onset": counts(reference, output, False, tolerance),
        "onset_and_duration": counts(reference, output, True, tolerance),
    }
    # Estimate one translation from performance notes only. Skip ambiguous
    # pitches with added or dropped attacks and require majority coverage.
    def attacks(notes):
        by_pitch = defaultdict(list)
        for note in notes:
            by_pitch[note.pitch].append(note.start)
        return by_pitch

    left, right = attacks(reference), attacks(output)
    pairs = [(a, b) for pitch, times in left.items() if len(times) == len(right[pitch])
             for a, b in zip(sorted(times), sorted(right[pitch]))]
    if (2 * len(pairs) > max(len(reference), len(output))
            and len({a for a, _ in pairs}) >= 3 and len({b for _, b in pairs}) >= 3):
        offset = median(b - a for a, b in pairs)
        result["offset_seconds"] = float(offset)
        shifted = [Note(n.pitch, n.start - offset, n.duration) for n in output]
        result["aligned_onset"] = counts(reference, shifted, False, tolerance)
        result["aligned_onset_and_duration"] = counts(reference, shifted, True, tolerance)
    return result


def evaluate_seconds(reference, output):
    tolerance = Fraction(1, 20)
    drums = drum_metrics(reference, output, tolerance)
    reference = [n for n in reference if not n.drum]
    output = [n for n in output if not n.drum]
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
        **drums,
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
