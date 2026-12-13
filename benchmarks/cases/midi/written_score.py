"""Compare single-part piano MusicXML on the written quarter-note timeline."""

import argparse
from collections import Counter
from dataclasses import dataclass
from fractions import Fraction
from itertools import combinations
import json
from math import lcm
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET

from beat_quality import digest

SEMITONES = dict(C=0, D=2, E=4, F=5, G=7, A=9, B=11)


@dataclass
class Attack:
    pitch: int
    start: Fraction
    duration: Fraction
    detached: bool
    staff: str = "1"
    voice: str = "1"


def unfold(measures):
    """Expand simple two-pass repeats, including a first ending before the repeat."""
    start = ending = None
    implicit_start = 0
    for i, bar in enumerate(measures):
        for bracket in bar.findall("barline/ending"):
            if bracket.get("number") not in ("1", "2"):
                raise ValueError("unsupported ending number")
            if bracket.get("type") == "start" and bracket.get("number") == "1":
                ending = i
        yield bar
        for repeat in bar.findall("barline/repeat"):
            if repeat.get("direction") == "forward" and start is None:
                start = i
            elif repeat.get("direction") == "backward" and repeat.get("times", "2") == "2":
                left = start if start is not None else implicit_start
                right = ending if ending is not None else i + 1
                if left >= right:
                    raise ValueError("empty repeated section")
                yield from measures[left:right]
                implicit_start = i + 1
                start = ending = None
            else:
                raise ValueError("unsupported repeat")
    if start is not None or ending is not None:
        raise ValueError("unfinished repeated section")


@dataclass(frozen=True)
class Measure:
    """One played measure, including an actual pickup or incomplete final bar."""
    start: Fraction
    length: Fraction
    meter: tuple[int, int] | None


def read_timeline(xml):
    """Read attacks and measure boundaries on the same unfolded timeline."""
    root = ET.fromstring(xml)
    parts = root.findall("part")
    if root.tag != "score-partwise" or len(parts) != 1 or root.find(".//transpose") is not None:
        raise ValueError("expected one non-transposing piano part")
    if any({"dacapo", "dalsegno", "tocoda", "fine"} & sound.attrib.keys() for sound in root.iter("sound")):
        raise ValueError("unsupported score jump")
    segments = []
    measures, entry = [], {}
    divisions = meter = None
    origin = Fraction(0)
    for bar in unfold(parts[0].findall("measure")):
        # A backward repeat restores the attributes at the original entry.
        divisions, meter = entry.setdefault(bar, (divisions, meter))
        cursor = end = origin
        previous = None
        for event in bar:
            if event.tag == "attributes" and event.find("divisions") is not None:
                divisions = int(event.findtext("divisions"))
            if event.tag == "attributes" and event.find("time") is not None:
                times = event.findall("time")
                if (cursor != origin or len(times) != 1 or len(times[0].findall("beats")) != 1
                        or len(times[0].findall("beat-type")) != 1):
                    raise ValueError("expected one simple time signature at the measure boundary")
                meter = int(times[0].findtext("beats")), int(times[0].findtext("beat-type"))
                if min(meter) <= 0:
                    raise ValueError("invalid time signature")
            if event.tag not in ("backup", "forward", "note"):
                continue
            if event.find("grace") is not None:
                previous = None
                continue
            if not divisions or divisions < 0 or event.find("duration") is None:
                raise ValueError("missing duration or invalid divisions")
            length = Fraction(event.findtext("duration")) / divisions
            if length <= 0:
                raise ValueError("expected positive duration")
            if event.tag != "note":
                previous = None
                cursor += length if event.tag == "forward" else -length
                if cursor < origin:
                    raise ValueError("backup before measure")
                end = max(end, cursor)
                continue
            chord = event.find("chord") is not None
            if chord and previous is None:
                raise ValueError("missing chord root")
            onset = previous.start if chord else cursor
            if not chord:
                cursor += length
            end = max(end, onset + length)
            if event.find("rest") is not None:
                previous = None
                continue
            step = event.findtext("pitch/step")
            alter = Fraction(event.findtext("pitch/alter", "0"))
            if step not in SEMITONES or alter.denominator != 1:
                raise ValueError("unsupported pitch")
            pitch = (12 * (int(event.findtext("pitch/octave")) + 1)
                     + SEMITONES[step] + int(alter))
            key = (event.findtext("staff", "1"), event.findtext("voice", "1"), pitch)
            flags = {tie.get("type") for tie in event.findall("tie")}
            detached = any(a.tag in ("staccato", "staccatissimo")
                           for a in event.findall("notations/articulations/*"))
            # Chord articulations are normally attached to the first pitch.
            current = Attack(pitch, onset, length, detached or (chord and previous.detached), key[0], key[1])
            if not chord:
                previous = current
            segments.append((current, key, flags))
        measures.append(Measure(origin, end - origin, meter))
        origin = end
    return join_ties(segments), measures


def read_score(xml):
    """Collect pitched attacks, joining contiguous ties within a staff."""
    return read_timeline(xml)[0]


def join_ties(segments):
    # Backup can place a tied continuation in a different voice, earlier
    # in the document. Resolve in time order, requiring exact adjacency.
    notes, ties = [], {}
    for current, (staff, voice, pitch), flags in sorted(segments, key=lambda s: s[0].start):
        attack = current
        if "stop" in flags:
            key = staff, pitch, current.start
            voices = ties.get(key, {})
            if voice not in voices and len(voices) != 1:
                raise ValueError("missing, discontinuous or ambiguous tie")
            attack = voices.pop(voice if voice in voices else next(iter(voices)))
            if not voices:
                del ties[key]
            attack.duration += current.duration
        else:
            notes.append(attack)
        if "start" in flags:
            key = staff, pitch, current.start + current.duration
            voices = ties.setdefault(key, {})
            if voice in voices:
                raise ValueError("ambiguous tie")
            voices[voice] = attack
    if ties or not notes:
        raise ValueError("unfinished tie or empty score")
    return sorted(notes, key=lambda n: (n.start, n.pitch, n.duration))


TRIPLET_SPANS = {Fraction(1, 3), Fraction(1, 6), Fraction(1, 12)}


def timeline(reference, prediction):
    """Describe the attack range without shifting or rescaling the scores."""
    def bounds(notes):
        start = min(n.start for n in notes)
        return start, max(n.start for n in notes) - start

    delta = ratio = None
    if reference and prediction:
        first, span = bounds(reference)
        actual, length = bounds(prediction)
        delta = float(actual - first)
        if span:
            ratio = float(length / span)
    return {"first_onset_delta_quarters": delta, "onset_span_ratio": ratio}


def triplet_errors(expected, actual):
    """Reserve all exact spans before matching remaining triplets by attack."""
    def attacks(spans, triplets_only=False):
        counts = Counter()
        for (pitch, start, duration), count in spans.items():
            if not triplets_only or duration in TRIPLET_SPANS:
                counts[pitch, start] += count
        return counts

    remaining = attacks(expected - actual)
    extra = attacks(actual - expected, triplets_only=True)
    wrong = (remaining & extra).total()
    return {"wrong_duration": wrong, "unmatched_onset": extra.total() - wrong}


def score(reference, prediction):
    """Match exact attacks and tied spans as multisets. Score detached pitches separately."""
    result = {"timeline": timeline(reference, prediction)}
    piano_staves = {n.staff for n in reference} == {"1", "2"}

    def events(notes):
        durations = Counter((n.pitch, n.start, n.duration) for n in notes)
        return {
            "onset": Counter((n.pitch, n.start) for n in notes),
            "staff_onset": Counter((n.pitch, n.start, n.staff) for n in notes) if piano_staves else Counter(),
            "duration": durations,
            "detached": Counter((n.pitch, n.start) for n in notes if n.detached),
            "triplet_spans": Counter({k: v for k, v in durations.items() if k[2] in TRIPLET_SPANS}),
        }

    reference_events, predicted_events = events(reference), events(prediction)
    for name, left in reference_events.items():
        right = predicted_events[name]
        matched = sum((left & right).values())
        expected, actual = sum(left.values()), sum(right.values())
        total = expected + actual
        result[name] = {"reference": expected, "output": actual, "matched": matched,
                        "precision": matched / actual if actual else None,
                        "recall": matched / expected if expected else None,
                        "f1": 2 * matched / total if total else None}
    result["triplet_spans"].update(triplet_errors(reference_events["duration"], predicted_events["duration"]))
    return result


def rhythm_family(note):
    """Classify exact timeline fractions, independent of notation spelling."""
    denominator = lcm(note.start.denominator, note.duration.denominator)
    odd = denominator // (denominator & -denominator)
    return {1: "binary", 3: "thirds"}.get(odd, "other")


def unique_attacks(notes):
    """Index unambiguous pitch and onset pairs, retaining duplicate keys as missing."""
    result = {}
    for note in notes:
        key = note.pitch, note.start
        result[key] = note if key not in result else None
    return result


def crossings(reference, prediction):
    """Follow adjacent, single-note attacks across middle C within a written voice."""
    expected, actual = unique_attacks(reference), unique_attacks(prediction)
    previous = {}
    widths = Counter((n.staff, n.voice, n.start) for n in reference)
    counts = dict(reference=0, common_onsets=0, same_staff=0, same_voice=0, connected=0)
    for note in sorted(reference, key=lambda n: n.start):
        part = note.staff, note.voice
        prior = previous.get(part)
        key = note.pitch, note.start
        if widths[(*part, note.start)] != 1 or expected[key] is None:
            previous.pop(part, None)
            continue
        previous[part] = note
        if (prior is None or prior.start + prior.duration != note.start
                or (prior.pitch < 60) == (note.pitch < 60)):
            continue
        counts["reference"] += 1
        a, b = actual.get((prior.pitch, prior.start)), actual.get(key)
        if a is None or b is None:
            continue
        counts["common_onsets"] += 1
        if a.staff != b.staff:
            continue
        counts["same_staff"] += 1
        if a.voice == b.voice:
            counts["same_voice"] += 1
            counts["connected"] += int(a.start + a.duration == b.start)
    return counts


def triplet_consistency(reference, expected, left, right):
    """Count complete, grid-aligned single-note triplets and adjacent pairs."""
    voices = {}
    for note in reference:
        line = voices.setdefault((note.staff, note.voice), {})
        key = note.pitch, note.start
        line[note.start] = expected[key] if note.start not in line else None

    def recovered(index, notes):
        voice = None
        for note in notes:
            match = index.get((note.pitch, note.start))
            if match is None or match.duration != note.duration:
                return False
            if voice is not None and voice != (match.staff, match.voice):
                return False
            voice = match.staff, match.voice
        return True

    groups = dict(reference=0, both_correct=0, one_correct=0)
    runs = groups.copy()
    for line in voices.values():
        for start, first in line.items():
            if first is None or first.duration not in TRIPLET_SPANS or start % (3 * first.duration):
                continue
            notes = [line.get(start + i * first.duration) for i in range(6)]
            for size, counts in [(3, groups), (6, runs)]:
                window = notes[:size]
                if any(n is None or n.duration != first.duration for n in window):
                    break
                counts["reference"] += 1
                correct = sum(recovered(index, window) for index in (left, right))
                counts["both_correct"] += int(correct == 2)
                counts["one_correct"] += int(correct == 1)
    return {"triplet_groups": groups, "triplet_runs": runs}


def consistency(reference, first, second):
    """Compare durations at unique reference attacks with no fitted alignment."""
    left, right = unique_attacks(first), unique_attacks(second)
    groups = {name: Counter() for name in ("all", "binary", "thirds", "other")}
    expected = unique_attacks(reference)
    for key, note in expected.items():
        if note is None:
            continue
        a, b = left.get(key), right.get(key)
        if a is None or b is None:
            outcome = "missing_or_ambiguous"
        elif a.duration == b.duration:
            outcome = "both_correct" if a.duration == note.duration else "same_wrong"
        elif note.duration in (a.duration, b.duration):
            outcome = "one_correct"
        else:
            outcome = "different_wrong"
        groups["all"][outcome] += 1
        groups[rhythm_family(note)][outcome] += 1

    result = triplet_consistency(reference, expected, left, right)
    result["ambiguous_reference_notes"] = len(reference) - groups["all"].total()
    for name, group in groups.items():
        common = group.total() - group["missing_or_ambiguous"]
        result[name] = {
            "reference": group.total(),
            **{key: group[key] for key in ("both_correct", "same_wrong", "one_correct",
                                           "different_wrong", "missing_or_ambiguous")},
            "common_onsets": common,
            "joint_recall": group["both_correct"] / group.total() if group.total() else None,
            "agreement": (group["both_correct"] + group["same_wrong"]) / common if common else None,
        }
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--captures", type=Path, help="verify activation identities against captures.json")
    parser.add_argument("--record-failures", action="store_true",
                        help="Keep unsupported scores and failed probes in coverage and return nonzero")
    for key in ("manifest", "data-dir", "probe", "activations", "output-dir"):
        parser.add_argument("--" + key, type=Path, required=True)
    args = parser.parse_args()
    cases = [case for case in json.loads(args.manifest.read_text())
             if case.get("midiNotation", {}).get("beatSource") == "beat-this"]
    if not cases or len({c["id"] for c in cases}) != len(cases):
        parser.error("expected unique Beat This! cases")
    if any(not c["id"] or Path(c["id"]).name != c["id"] for c in cases):
        parser.error("case IDs must be file names")
    provenance = {}
    desktop_runs = {}
    if args.captures:
        captures = json.loads(args.captures.read_bytes())
        if (captures["manifest_sha256"] != digest(args.manifest)
                or [r["id"] for r in captures["cases"]] != [c["id"] for c in cases]):
            raise ValueError("capture manifest or case list mismatch")
        for row in captures["cases"]:
            path = args.activations / (row["id"] + ".json")
            if "failure" in row:
                if path.exists():
                    raise ValueError("unexpected activation for failed capture")
            elif not path.is_file() or digest(path) != row["activations_sha256"]:
                raise ValueError(f"activation mismatch for {row['id']}")
            else:
                desktop_runs[row["id"]] = row["results_sha256"]
        provenance["captures_sha256"] = digest(args.captures)
    args.output_dir.mkdir(parents=True)
    rows = []
    works = {}
    for case in cases:
        paths = {}
        for role in ("input", "reference_visual"):
            info = case["files"][role]
            path = args.data_dir / info["path"]
            if digest(path) != info["sha256"]:
                raise ValueError(f"{role} hash mismatch: {path}")
            paths[role] = path
        raw = args.activations / (case["id"] + ".json")
        row = {"id": case["id"], "input_sha256": {role: case["files"][role]["sha256"] for role in paths}}
        rows.append(row)
        if case["id"] in desktop_runs:
            row["desktop_sha256"] = desktop_runs[case["id"]]
        if args.record_failures and not raw.is_file():
            row["failure"] = "missing activation"
            continue
        row["activations_sha256"] = digest(raw)
        try:
            xml = subprocess.check_output([args.probe, paths["input"], raw, "--musicxml"])
        except subprocess.CalledProcessError as error:
            if not args.record_failures:
                raise
            row["failure"] = f"probe exit {error.returncode}"
            continue
        prediction = args.output_dir / (case["id"] + ".musicxml")
        with prediction.open("xb") as output:
            output.write(xml)
        row["prediction_sha256"] = digest(prediction)
        stage = "reference"
        try:
            reference = read_score(paths["reference_visual"].read_bytes())
            stage = "prediction"
            prediction_notes = read_score(xml)
        except (ValueError, ET.ParseError) as error:
            if not args.record_failures:
                raise
            row["failure"] = f"{stage}: {error}"
            continue
        result = score(reference, prediction_notes)
        result["crossings"] = crossings(reference, prediction_notes)
        work = case["files"]["reference_visual"]["sha256"]
        works.setdefault(work, (reference, {}))[1].setdefault(
            case["files"]["input"]["sha256"], (case["id"], prediction_notes))
        row.update(result)
    pairs = [{"reference_sha256": work, "ids": [a, b], **consistency(reference, left, right)}
             for work, (reference, performances) in works.items()
             for (a, left), (b, right) in combinations(performances.values(), 2)]
    with (args.output_dir / "results.json").open("x", encoding="utf-8") as output:
        json.dump({**provenance, "manifest_sha256": digest(args.manifest), "scorer_sha256": digest(Path(__file__)),
                   "probe_sha256": digest(args.probe), "cases": rows, "pairs": pairs}, output, indent=2)
        output.write("\n")
    if failures := sum("failure" in row for row in rows):
        raise SystemExit(f"{failures}/{len(rows)} unscored, see results.json")


if __name__ == "__main__":
    main()
