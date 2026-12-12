"""Compare written events by bar ordinal, using LilyPond's observed score grid."""

from bisect import bisect_right
from collections import Counter
from fractions import Fraction as F
from itertools import accumulate
from pathlib import Path
import sys

from audit import STEP

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "omr"))
from structure import page, totals


def pitched(bars):
    result = []
    for events in bars:
        notes = Counter()
        for (at, key, duration), multiplicity in events.items():
            if key[0] == "pitch":
                _, step, alter, octave = key
                pitch = 12 * (octave + 1) + STEP[step] + F(alter)
                notes[pitch, F(at), F(duration)] += multiplicity
        result.append(notes)
    return result


def observed(events, source):
    """The grid event may arrive after a bar starts or during a pickup."""
    ends = [4 * F(*e[2][0]) for e in events if e[0] == "end"]
    if len(ends) != 1 or ends[0] <= 0 or any(e[0] in ("reject", "unsupported") for e in events):
        raise ValueError("expected one supported metered score")
    end = ends[0]
    starts = set()
    for e in events:
        if e[0] == "grid":
            start = 4 * (F(*e[2][0]) - F(*e[4][0]))
            if 0 <= start <= end:
                starts.add(start)
    if not starts:
        raise ValueError("missing measure grid")
    edges = sorted(starts | {F(0), end})
    bars = [Counter() for _ in edges[1:]]
    # Auxiliary voices used to draw cross-voice slurs have no playback.
    silent = {i for i, line in enumerate(source.splitlines(), 1)
              if r'\remove "Note_performer"' in line and r'\hideNotes' in line}
    excluded = 0
    for e in events:
        if e[0] != "note" or F(*e[2][1]):
            continue
        if e[3] and e[3][0] in silent:
            excluded += 1
            continue
        step, octave, alter = e[4][0]
        pitch = 12 * (octave + 1) + STEP["CDEFGAB"[step]] + F(*alter)
        at = 4 * F(*e[2][0])
        if not 0 <= at < end:
            raise ValueError("note outside the observed grid")
        i = bisect_right(edges, at) - 1
        bars[i][pitch, at - edges[i], 4 * F(*e[4][1][0])] += 1
    return edges, bars, excluded


def attacks(bars):
    result = []
    for bar in bars:
        notes = Counter()
        for (pitch, at, _), n in bar.items():
            notes[pitch, at] += n
        result.append(notes)
    return result


def absolute(bars, edges):
    notes = Counter()
    for start, bar in zip(edges, bars):
        for (pitch, at), n in bar.items():
            notes[pitch, start + at] += n
    return notes


def metrics(expected, actual):
    return {"onset": totals(attacks(expected), attacks(actual)),
            "duration": totals(expected, actual)}


def compare(reference, recognized, events, *, count=None, source="", allow_shared_unit=False):
    original = page(reference)
    omr = page(recognized, allow_shared_unit=allow_shared_unit)
    edges, output, excluded = observed(events, source)
    counts = {"reference": original["measure_count"], "recognized": omr["measure_count"],
              "rendered": len(output)}
    if count is None and counts["reference"] != counts["recognized"]:
        raise ValueError("different XML bar counts require an explicit verified prefix")
    size = counts["reference"] if count is None else count
    if not 0 < size <= min(counts["reference"], counts["recognized"]):
        raise ValueError("invalid reference prefix")
    lengths = []
    for row in original["lengths"][:size]:
        if len(set(row)) != 1 or F(row[0]) <= 0:
            raise ValueError("ambiguous reference measure length")
        lengths.append(F(row[0]))
    starts = list(accumulate(lengths, initial=F(0)))
    ref = pitched(original["events"][:size])
    raw = pitched(omr["events"][:size])
    if count is not None:
        output = output[:size]
    rendered = metrics(ref, output)
    rendered["absolute"] = totals([absolute(attacks(ref), starts)], [absolute(attacks(output), edges)])
    bars = []
    for i, target in enumerate(ref):
        actual = output[i] if i < len(output) else Counter()
        before, after = target & raw[i], target & actual
        bars.append({
            "ordinal": i + 1, "reference_length": str(lengths[i]),
            "input_lengths": omr["lengths"][i],
            "start_error": str(edges[i] - starts[i]) if i < len(output) else None,
            "length_error": str(edges[i+1] - edges[i] - lengths[i]) if i < len(output) else None,
            "recognized": totals([target], [raw[i]]), "rendered": totals([target], [actual]),
            "preserved": totals([raw[i]], [actual]),
            "lost": sum((before - after).values()), "gained": sum((after - before).values()),
        })
    return {"counts": counts, "evaluated": size, "excluded_helper_notes": excluded,
            "inferred_divisions_parts": omr["inferred_divisions_parts"],
            "recognized": metrics(ref, raw), "rendered": rendered,
            "preserved": metrics(raw, output), "bars": bars}
