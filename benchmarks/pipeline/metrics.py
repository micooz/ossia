"""Compare score playback against reference notation in quarter-note units."""

import re
from collections import Counter, defaultdict, deque
from dataclasses import dataclass, replace
from fractions import Fraction
from pathlib import Path


@dataclass(frozen=True)
class Note:
    pitch: int
    start: Fraction
    duration: Fraction
    drum: bool = False


def read_midi(path: Path) -> dict:
    import mido
    midi = mido.MidiFile(path)
    if midi.type == 2 or midi.ticks_per_beat <= 0:
        raise ValueError("only MIDI format 0/1 with metrical ticks is supported")
    notes = []
    pedal = []
    zero_duration_notes = 0
    signatures = set()
    keys = set()
    for track in midi.tracks:
        tick = 0
        active = defaultdict(deque)
        for event in track:
            tick += event.time
            if event.type == "time_signature":
                signatures.add((Fraction(tick, midi.ticks_per_beat), event.numerator, event.denominator))
            elif event.type == "control_change" and event.control == 64:
                pedal.append((Fraction(tick, midi.ticks_per_beat), event.channel, event.value))
            elif event.type == "key_signature":
                keys.add((Fraction(tick, midi.ticks_per_beat), event.key))
            elif event.type == "note_on" and event.velocity:
                if event.channel == 9:
                    notes.append(Note(event.note, Fraction(tick, midi.ticks_per_beat), Fraction(0), drum=True))
                    continue
                active[event.channel, event.note].append(tick)
            elif event.type in ("note_off", "note_on"):
                if event.channel == 9:
                    continue
                key = (event.channel, event.note)
                if not active[key]:
                    raise ValueError(f"unmatched MIDI note-off: {key}")
                start = active[key].popleft()
                if tick == start:
                    zero_duration_notes += 1
                    continue
                if tick < start:
                    raise ValueError(f"negative-length MIDI note: {key}")
                notes.append(Note(event.note, Fraction(start, midi.ticks_per_beat), Fraction(tick-start, midi.ticks_per_beat)))
        if any(active.values()):
            raise ValueError("unterminated MIDI notes")
    # Preserve off/on order at one tick on a channel, independent of track order.
    pedal.sort(key=lambda e: e[:2])
    return {"ppqn": midi.ticks_per_beat, "notes": sorted(notes, key=lambda n: (n.start, n.pitch, n.duration)), "pedal": pedal,
            "time_signatures": sorted(signatures), "keys": sorted(keys), "zero_duration_notes_excluded": zero_duration_notes}


def playback_origin(source, ppqn):
    """Count only Ossia's playback-only skip, never written rests or grace notes."""
    match = re.search(r"(?m)^\s*\\new\s+Devnull\s*\{\s*\\grace\s*\{\s*s4\*(\d+)/225\s*\}", source)
    return int(match[1]) * ppqn // 1000 if match else 0


def read_score_midi(path, source):
    """Use written positions for note and meter scoring, retaining absolute CC64 times."""
    result = read_midi(path)
    lead = playback_origin(source, result["ppqn"])
    result["lead_in_ticks"] = lead
    if not lead:
        return result
    origin = Fraction(lead, result["ppqn"])
    result["notes"] = [replace(n, start=n.start - origin) for n in result["notes"]]
    for key in ("time_signatures", "keys"):
        events = result[key]
        # LilyPond may issue a default meter during the silent grace.
        initial = [e for e in events if e[0] <= origin]
        result[key] = [(max(Fraction(0), t - origin), *values)
                       for t, *values in events if not initial or t >= initial[-1][0]]
    return result


def compare_pedal(before, after):
    """Compare CC64 in exact quarter notes, including controller value and channel."""
    result = {"before": len(before), "after": len(after), "exact": before == after}
    if before != after:
        index = next((i for i, pair in enumerate(zip(before, after)) if pair[0] != pair[1]),
                     min(len(before), len(after)))

        def describe(events):
            if index >= len(events):
                return None
            time, channel, value = events[index]
            return {"quarter": str(time), "channel": channel, "value": value}

        result["first_difference"] = {"index": index, "before": describe(before), "after": describe(after)}
    return result


def match_notes(reference: list[Note], output: list[Note], duration: bool, tolerance=Fraction(1, 8)) -> dict:
    """Map output indices to reference indices using maximum one-to-one matching."""
    by_pitch = defaultdict(list)
    for index, note in enumerate(output):
        by_pitch[note.pitch].append((index, note))
    candidates = []
    for note in reference:
        options = [(i, other) for i, other in by_pitch[note.pitch]
                   if abs(note.start - other.start) <= tolerance
                   and (not duration or abs(note.duration - other.duration) <= max(tolerance, note.duration / 5))]
        options.sort(key=lambda item: (abs(note.start-item[1].start), abs(note.duration-item[1].duration)))
        candidates.append([i for i, _ in options])
    matched = {}

    def augment(index, visited):
        for output_index in candidates[index]:
            if output_index in visited:
                continue
            visited.add(output_index)
            if output_index not in matched or augment(matched[output_index], visited):
                matched[output_index] = index
                return True
        return False

    for index in range(len(reference)):
        augment(index, set())
    return matched


def counts(reference: list[Note], output: list[Note], duration: bool, tolerance=Fraction(1, 8)) -> dict:
    """Maximum one-to-one matching by pitch, onset and optional duration."""
    matched = match_notes(reference, output, duration, tolerance)
    n = len(matched)
    return {"reference": len(reference), "output": len(output), "matched": n,
            "precision": n / len(output) if output else None,
            "recall": n / len(reference) if reference else None,
            "f1": 2*n / (len(reference)+len(output)) if reference or output else None}


def complexity(notes: list[Note]) -> dict:
    """Timing proxies, not a substitute for written notation or visual review."""
    def on_grid(value, step):
        return (value / step).denominator == 1
    n = len(notes)
    return {"notes": n,
            "shorter_than_32nd_share": sum(note.duration < Fraction(1, 8) for note in notes) / n if n else None,
            "onset_off_16th_grid_share": sum(not on_grid(note.start, Fraction(1, 4)) for note in notes) / n if n else None,
            "onset_off_16th_and_triplet_grid_share": sum(not on_grid(note.start, Fraction(1, 4)) and not on_grid(note.start, Fraction(1, 3)) for note in notes) / n if n else None}


def guitar_ledger_estimate(notes: list[Note], source: str) -> dict | None:
    """Approximate ledger burden for a single-clef, automatically written guitar part."""
    import re
    clefs = set(re.findall(r'\\clef\s+"([^"]+)"', source))
    if len(clefs) != 1 or not clefs <= {"treble", "treble_8"}:
        return None
    clef = next(iter(clefs))
    # LilyPond positions sounding pitches one octave higher in treble_8.
    shift = 12 if clef == "treble_8" else 0
    if re.search(r"\\transposition\s+c(?=\s)", source):
        shift += 12
    diatonic = [0, 0, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6]
    burdens = []
    for note in notes:
        pitch = note.pitch + shift
        position = 7 * (pitch // 12 - 1) + diatonic[pitch % 12]
        burdens.append(max(0, (30-position)//2, (position-38)//2))
    return {"clef": clef, "notes": len(burdens), "average_ledger_lines": sum(burdens)/len(burdens) if burdens else None,
            "three_or_more_share": sum(n >= 3 for n in burdens)/len(burdens) if burdens else None,
            "assumption": "enharmonic spelling approximated from pitch class"}


DRUM_FAMILIES = {
    "kick": (35, 36), "snare": (37, 38, 40), "hi_hat": (42, 44, 46),
    "tom": (41, 43, 45, 47, 48, 50), "cymbal": (49, 51, 52, 53, 55, 57, 59),
}


def drum_metrics(reference, output, tolerance):
    """Separate one-to-one onset matching by GM key and by acoustic family."""
    ref = [n for n in reference if n.drum]
    out = [n for n in output if n.drum]
    if not ref and not out:
        return {}
    keys = sorted({n.pitch for n in ref + out})
    families = {name: group for name, group in DRUM_FAMILIES.items() if set(keys).intersection(group)}
    for key in keys:
        if not any(key in group for group in families.values()):
            families[f"other_{key}"] = (key,)

    def group(notes, group_keys):
        return [Note(0, n.start, Fraction(0)) for n in notes if n.pitch in group_keys]

    def compare(group_keys):
        return counts(group(ref, group_keys), group(out, group_keys), False, tolerance)

    def coarse(notes):
        return [Note(i, n.start, Fraction(0)) for i, group_keys in enumerate(families.values())
                for n in notes if n.pitch in group_keys]

    return {"drums": {"exact": counts(ref, out, False, tolerance),
                      "family": counts(coarse(ref), coarse(out), False, tolerance),
                      "by_key": {str(k): compare((k,)) for k in keys},
                      "by_family": {name: compare(group_keys) for name, group_keys in families.items()}}}


def evaluate(reference: list[Note], output: list[Note]) -> dict:
    drums = drum_metrics(reference, output, Fraction(1, 32))
    reference = [n for n in reference if not n.drum]
    output = [n for n in output if not n.drum]
    a = Counter(note.pitch for note in reference)
    b = Counter(note.pitch for note in output)
    pitches = sum((a & b).values())
    result = {"pitch_multiset": {"matched": pitches, "reference": len(reference), "output": len(output),
                                  "f1": 2*pitches/(len(reference)+len(output)) if reference or output else None},
              "onset": counts(reference, output, False),
              "onset_and_duration": counts(reference, output, True),
              "onset_strict": counts(reference, output, False, Fraction(1, 32)),
              "onset_and_duration_strict": counts(reference, output, True, Fraction(1, 32)),
              "complexity_reference": complexity(reference), "complexity_output": complexity(output)}
    if reference and output:
        first_reference = min(n.start for n in reference)
        first_output = min(n.start for n in output)
        shift = first_output - first_reference
        aligned = [Note(n.pitch, n.start-shift, n.duration) for n in output]
        result["first_note_alignment_diagnostic"] = {"shift_quarters": str(shift), "onset": counts(reference, aligned, False), "onset_and_duration": counts(reference, aligned, True)}
        result["pulse_level_diagnostic"] = {}
        for factor in (Fraction(1, 2), Fraction(2)):
            scaled = [Note(n.pitch, (n.start-first_output)*factor+first_reference, n.duration*factor) for n in output]
            result["pulse_level_diagnostic"][str(factor)] = {"onset": counts(reference, scaled, False), "onset_and_duration": counts(reference, scaled, True)}
    return {**result, **drums}


def pitch_retention(source: list[Note], output: list[Note]) -> dict:
    source = [n for n in source if not n.drum]
    output = [n for n in output if not n.drum]
    a, b = Counter(n.pitch for n in source), Counter(n.pitch for n in output)
    return {"input": len(source), "output": len(output), "matched": sum((a & b).values()),
            "missing": sum((a-b).values()), "extra": sum((b-a).values())}


def notation_complexity(music: dict | None) -> dict | None:
    if not music:
        return None
    source, performance = music.get("source", {}), music.get("performance", {})
    written, attacks = source.get("noteTokens"), performance.get("notesTotal")
    complete = source.get("status") == "complete" and performance.get("status") == "complete"
    return {"written_noteheads": written, "performed_attacks": attacks, "voices": source.get("voices"),
            "noteheads_per_attack": written / attacks if complete and written is not None and attacks else None,
            "source_status": source.get("status"), "performance_status": performance.get("status")}
