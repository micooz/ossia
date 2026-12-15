"""Stage-specific measurements on actual product exports."""

from collections import defaultdict
from dataclasses import replace
from fractions import Fraction
import sys
import subprocess
import shutil
from pathlib import Path
import xml.etree.ElementTree as ET

import mido
from metrics import Note, counts

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "cases/midi"))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "cases/musicxml"))
from bar_quality import compare
from written_score import read_timeline
from beat_quality import match
from performance_meter import pulses


def written(reference, directory, engine):
    import roundtrip

    details = {}
    try:
        analysis = directory / "notation"
        analysis.mkdir()
        shutil.copyfile(directory / "output.ly", analysis / "score.ly")
        trace = roundtrip.extract(analysis, engine)
        notes, measures, pickup = notation_timeline(trace)
        # The exported pickup still determines the playback grid when the
        # reference MusicXML cannot be compared to the written score.
        details["pickup_quarters"] = str(pickup)
        scores = compare(reference_timeline(reference), (notes, measures))
        result = scores["ordered"]
        result.pop("bars")
        aligned = {key: scores["aligned"][key] for key in ("rhythm_f1", "pitch_rhythm_f1")}
        return dict(status="scored", source="lilypond-events", aligned=aligned, **details, **result)
    except (ET.ParseError, ValueError, ZeroDivisionError, RuntimeError, subprocess.CalledProcessError) as exc:
        return dict(status="unavailable", reason=str(exc), **details)


def programs(path, seconds=False, limit=None):
    """Collect pitched attacks under the active GM program in score or performance time."""
    midi = mido.MidiFile(path)
    events = midi if seconds else mido.merge_tracks(midi.tracks)
    instruments = defaultdict(int)
    groups = defaultdict(list)
    now = 0
    for event in events:
        now += event.time
        if limit is not None and now >= limit:
            break
        if event.type == "program_change":
            instruments[event.channel] = event.program
        if event.type == "note_on" and event.velocity and event.channel != 9:
            pos = Fraction(str(now)) if seconds else Fraction(now, midi.ticks_per_beat)
            groups[instruments[event.channel]].append(Note(event.note, pos, Fraction(0)))
    return groups


def assigned(reference, output, seconds=False, limit=None, selected=None):
    left = programs(reference, seconds, limit)
    if selected is not None:
        left = {selected: left[selected]}
    right = programs(output, seconds, limit)

    def voices(groups):
        return [
            replace(n, pitch=n.pitch + 128 * (program // 8)) for program, row in groups.items() for n in row
        ]

    return dict(
        onset=counts(
            [n for notes in left.values() for n in notes],
            [n for notes in right.values() for n in notes],
            False,
            Fraction(1, 20) if seconds else Fraction(1, 8),
        ),
        reference_programs=sorted(left),
        output_programs=sorted(right),
        family_onset=counts(
            voices(left), voices(right), False, Fraction(1, 20) if seconds else Fraction(1, 8)
        ),
    )


def remap_drums(events, mapping):
    return [replace(n, pitch=mapping.get(str(n.pitch), n.pitch)) if n.drum else n for n in events]


def score_grid(annotations, path, *, pickup=0, offset=None, lead_ticks=0):
    """ASAP beat annotations vs the exported playback grid, never raw model peaks."""
    beats, down = [], []
    for line in annotations.read_text().splitlines():
        values = line.split("\t")
        if len(values) < 3 or values[2].split(",")[0] not in ("b", "db", "bR"):
            raise ValueError("invalid ASAP beat label")
        beats.append(float(values[0]))
        if values[2].startswith("db"):
            down.append(beats[-1])
    if not beats or not down:
        raise ValueError("beat reference unavailable")
    mid = mido.MidiFile(path)
    tempo = 500000
    numerator = denominator = 4
    tick = pos = 0
    pickup_tick = Fraction(pickup) * mid.ticks_per_beat
    if pickup_tick < 0:
        raise ValueError("negative pickup")
    pulse = lead_ticks + pickup_tick % mid.ticks_per_beat
    step = mid.ticks_per_beat
    output, barlines = [], []
    origin = lead_ticks + pickup_tick
    for event in mido.merge_tracks(mid.tracks):
        end = tick + event.time
        while pulse < end:
            stamp = pos + float(pulse - tick) * tempo / 1e6 / mid.ticks_per_beat
            output.append(stamp)
            if (pulse - origin) % (Fraction(mid.ticks_per_beat * 4 * numerator, denominator)) == 0:
                barlines.append(stamp)
            pulse += step
        pos += event.time * tempo / 1e6 / mid.ticks_per_beat
        tick = end
        if event.type == "set_tempo":
            tempo = event.tempo
        elif event.type == "time_signature":
            numerator, denominator = event.numerator, event.denominator
            step = Fraction(4 * mid.ticks_per_beat * numerator,
                            denominator * pulses(numerator, denominator))
            if tick <= lead_ticks:
                pulse = lead_ticks + pickup_tick % step
            else:
                origin = pulse = tick
    scores = dict(beat=match(beats, output), downbeat=match(down, barlines))
    if offset is not None:
        # Shift the earlier clock forward so no leading beats are discarded.
        def aligned(reference, played):
            return match([t + max(0, offset) for t in reference],
                         [t - min(0, offset) for t in played])

        scores.update(aligned_beat=aligned(beats, output), aligned_downbeat=aligned(down, barlines))
    return scores


def notation_timeline(path):
    """Read the product's unmodified LilyPond event trace, including its final boundary."""
    import json
    from audit import parse_ly
    from roundtrip import sounding_notes
    from written_score import Measure, Attack

    boundaries = {}
    pickup = Fraction(0)
    end = None
    for line in path.read_text().splitlines():
        event = json.loads(line)
        if event[0] in ("reject", "unsupported"):
            raise ValueError("unverified notation event: " + str(event[-1]))
        if event[0] == "end":
            end = 4 * Fraction(*event[2][0])
        if event[0] == "grid":
            start = 4 * Fraction(*event[2][0])
            position, length, n, d = event[4]
            pos = Fraction(*position)
            if pos > 0 or (pos < 0 and (start != 0 or -pos >= Fraction(*length))):
                raise ValueError("incomplete or ambiguous measure origin")
            # LilyPond reports a negative measurePosition at the pickup.
            # The next grid event can already be the second full measure.
            # A silent grace may have emitted a provisional 4/4 at zero.
            boundaries[start] = (n, d)
            if pos < 0:
                pickup = -4 * pos
                boundaries[pickup] = (n, d)
    bars = list(boundaries.items())
    if not bars or end is None or bars[0][0] != 0:
        raise ValueError("missing written boundaries")
    if bars[-1][0] > end or any(a[0] >= b[0] for a, b in zip(bars, bars[1:])):
        raise ValueError("invalid written boundary order")
    if bars[-1][0] == end:
        bars.pop()
    measures = [
        Measure(t, (bars[i + 1][0] if i + 1 < len(bars) else end) - t, meter)
        for i, (t, meter) in enumerate(bars)
    ]
    keys = sounding_notes(parse_ly(path)[0])
    notes = [Attack(p, t, d, False) for p, t, d in sorted(keys.elements(), key=lambda item: item[1])]
    if not notes or not measures or notes[-1].start >= end:
        raise ValueError("empty or truncated timeline")
    return notes, measures, pickup


def reference_timeline(reference):
    root = ET.parse(reference).getroot()
    parts = root.findall("part")
    if len(parts) <= 1:
        return read_timeline(reference.read_bytes())
    notes = []
    measures = None
    for part in parts:
        doc = ET.Element("score-partwise")
        doc.append(part)
        events, bars = read_timeline(ET.tostring(doc))
        if measures is not None and bars != measures:
            raise ValueError("reference parts have different measures")
        measures = bars
        notes.extend(events)
    return sorted(notes, key=lambda n: n.start), measures


def verify_route(case, report, audio_service, audio_model):
    """Require observed routing. Automatic timing may legitimately choose the MIDI grid."""
    options = case["midiNotation"]
    used = report.get("modelsUsed")
    if report.get("midiNotation") != options or not isinstance(used, list):
        raise ValueError("unknown or mismatched notation settings")
    expected = []
    if audio_model:
        muscriptor = audio_service.startswith("muscriptor-")
        expected.append("muscriptor" if muscriptor else audio_service)
        model = report.get("audioModel") or {}
        revision = audio_model.parent.name if muscriptor else audio_model.name
        if model.get("revision") != revision or (muscriptor and model.get("variant") != audio_model.name):
            raise ValueError("wrong transcription weights")
    timing = options.get("beatSource", options["engine"])
    if timing in ("beat-this", "duet"):
        expected.append(timing)
    if timing == "auto" and case["trial"]["mode"] == "auto-enabled" and "beat-this" in used:
        expected.append("beat-this")
    if used != expected:
        raise ValueError(f"expected {expected}, observed {used}")
