"""Rescore verified written piano runs by played measure, with diagnostic edit counts."""

import argparse
from collections import Counter, defaultdict
from fractions import Fraction
from itertools import zip_longest
import json
from pathlib import Path
from statistics import mean, median

from beat_quality import digest
from written_score import read_timeline


def edits(reference, output):
    """Reserve exact notes, then charge a single changed field or an insertion/deletion."""
    expected, actual = Counter(reference), Counter(output)
    left, right = expected - actual, actual - expected
    counts = Counter()
    for label, i, j in (("duration", 0, 1), ("move", 0, 2), ("pitch", 1, 2)):
        # Group by the two unchanged fields. Stable order resolves repeated unisons.
        groups = defaultdict(list)
        for note in sorted(right.elements(), reverse=True):
            groups[note[i], note[j]].append(note)
        for note in sorted(left.elements()):
            candidates = groups[note[i], note[j]]
            if candidates:
                right[candidates.pop()] -= 1
                left[note] -= 1
                counts[label] += 1
    if left.total():
        counts["add"] = left.total()
    if right.total():
        counts["remove"] = right.total()
    return counts


def split_bars(timeline):
    """Assign each attack and its complete tied duration to its starting measure."""
    notes, measures = timeline
    bars = []
    index = 0
    for measure in measures:
        if not measure.meter or measure.length <= 0:
            raise ValueError("bar scoring requires a meter and a positive measure span")
        events = []
        while index < len(notes) and notes[index].start < measure.start + measure.length:
            n = notes[index]
            events.append((n.pitch, n.start - measure.start, n.duration))
            index += 1
        bars.append((measure, events))
    return bars


def align(left, right):
    """Monotone pitch-only alignment. Never use rhythm, meter or reference time to fit."""
    # Twice the cost of a gap exceeds the largest substitution cost. Keep
    # one traceback byte per cell and only the previous row of scores.
    def fingerprint(bar):
        return Counter(p for p, _, _ in bar[1]), len(bar[1])

    columns = list(map(fingerprint, right))
    width = len(right) + 1
    gap = 0.6
    previous = [j * gap for j in range(width)]
    trace = [bytearray([2]) * width]
    for i, (pitches, size) in enumerate(map(fingerprint, left), 1):
        current = [i * gap]
        path = bytearray(width)
        path[0] = 1
        for j, (other, count) in enumerate(columns, 1):
            total = size + count
            distance = 1 - 2 * (pitches & other).total() / total if total else 0
            diagonal = previous[j - 1] + distance
            up, across = previous[j] + gap, current[-1] + gap
            best = min(diagonal, up, across)
            current.append(best)
            path[j] = 0 if best == diagonal else 1 if best == up else 2
        trace.append(path)
        previous = current

    pairs = []
    i, j = len(left), len(right)
    while i or j:
        direction = trace[i][j]
        pairs.append((i - 1 if direction != 2 else None, j - 1 if direction != 1 else None))
        i -= direction != 2
        j -= direction != 1
    return reversed(pairs)


def f1(matches, total):
    """Compute multiset F1 from the sum of reference and output sizes."""
    return 2 * matches / total if total else None


def measure_scores(left, right, pairs):
    """Count notes and whole bars, retaining unmatched positions in both denominators."""
    def signature(bar):
        return f"{bar.meter[0]}/{bar.meter[1]}" if bar else None

    rows, total_edits = [], Counter()
    for i, j in pairs:
        a, ref = left[i] if i is not None else (None, [])
        b, out = right[j] if j is not None else (None, [])
        rhythm = (Counter(n[1:] for n in ref) & Counter(n[1:] for n in out)).total()
        joint = (Counter(ref) & Counter(out)).total()
        costs = edits(ref, out)
        if not a:
            costs["remove_bar"] += 1
        elif not b:
            costs["add_bar"] += 1
        total_edits.update(costs)
        paired = bool(a and b)
        meter = paired and a.meter == b.meter
        length = paired and a.length == b.length
        total = len(ref) + len(out)
        rows.append(dict(reference=i + 1 if a else None, output=j + 1 if b else None,
                         reference_meter=signature(a), output_meter=signature(b),
                         reference_length=str(a.length) if a else None, output_length=str(b.length) if b else None,
                         reference_notes=len(ref), output_notes=len(out), matched=joint,
                         rhythm_matches=rhythm, rhythm_f1=f1(rhythm, total),
                         pitch_rhythm_f1=f1(joint, total), edits=costs,
                         meter_error=paired and not meter, length_error=paired and not length,
                         exact_rhythm=meter and length and 2 * rhythm == total,
                         exact_pitch_rhythm=meter and length and 2 * joint == total))

    def count(key):
        return sum(row[key] for row in rows)

    total = count("reference_notes") + count("output_notes")
    positions = len(rows)
    note_edits = total_edits.total() - total_edits["add_bar"] - total_edits["remove_bar"]
    return dict(reference_bars=len(left), output_bars=len(right), positions=positions,
                reference_notes=count("reference_notes"), output_notes=count("output_notes"),
                mean_bar_rhythm_f1=mean(r["rhythm_f1"] for r in rows if r["rhythm_f1"] is not None),
                rhythm_f1=f1(count("rhythm_matches"), total), pitch_rhythm_f1=f1(count("matched"), total),
                exact_rhythm_bars=count("exact_rhythm"), exact_rhythm_rate=count("exact_rhythm") / positions,
                exact_pitch_rhythm_rate=count("exact_pitch_rhythm") / positions,
                meter_errors=count("meter_error"), length_errors=count("length_error"),
                edits=total_edits, note_edits_per_100=100 * note_edits / count("reference_notes"),
                affected_positions=positions - count("exact_pitch_rhythm"), bars=rows)


def global_changes(ref, out):
    """Evaluate fixed whole-score transformations without changing either bar score."""
    target = Counter((n.pitch, n.start, n.duration) for n in ref)
    original = target & Counter((n.pitch, n.start, n.duration) for n in out)
    scores = {}
    for name, scale, shift in (("original", 1, 0), ("half", Fraction(1, 2), 0),
                               ("double", 2, 0), ("shift", 1, ref[0].start - out[0].start)):
        events = Counter((n.pitch, n.start * scale + shift, n.duration * scale) for n in out)
        correct = target & events
        matched = correct.total()
        scores[name] = dict(matched=matched, f1=f1(matched, len(ref) + len(out)),
                            recovered=(correct - original).total(), lost=(original - correct).total(),
                            unmatched_reference=len(ref) - matched, unmatched_output=len(out) - matched,
                            shift_quarters=str(shift), scale=str(scale))
    return scores


def compare(reference, prediction):
    """Keep the primary ordinal comparison independent of both diagnostics."""
    left, right = split_bars(reference), split_bars(prediction)
    ordered = zip_longest(range(len(left)), range(len(right)))
    return {"ordered": measure_scores(left, right, ordered),
            "aligned": measure_scores(left, right, align(left, right)),
            "global": global_changes(reference[0], prediction[0])}


def summary(rows):
    """Give each work equal weight after averaging its scored performances."""
    works = defaultdict(list)
    for row in rows:
        works[row["input_sha256"]["reference_visual"]].append(row)
    covered = [[r for r in group if "failure" not in r] for group in works.values()]
    covered = [group for group in covered if group]
    result = dict(selected=len(rows), scored=sum(map(len, covered)), works=len(works),
                  scored_works=len(covered), failures=Counter(r["failure"] for r in rows if "failure" in r))
    for mode in ("ordered", "aligned"):
        result[mode] = {}
        for key in ("rhythm_f1", "mean_bar_rhythm_f1", "pitch_rhythm_f1", "exact_rhythm_rate", "exact_pitch_rhythm_rate",
                    "note_edits_per_100"):
            values = [mean(r[mode][key] for r in group) for group in covered]
            result[mode][key] = dict(mean=mean(values), median=median(values)) if values else None
    return result


def evaluate(manifest, data, run):
    """Check source, prediction and manifest identities before aggregating a run."""
    results = run / "results.json"
    report = json.loads(results.read_bytes())
    cases = [c for c in json.loads(manifest.read_bytes())
             if c.get("midiNotation", {}).get("beatSource") == "beat-this"]
    ids = [c["id"] for c in cases]
    if (not ids or len(set(ids)) != len(ids) or any(not k or Path(k).name != k for k in ids)
            or report["manifest_sha256"] != digest(manifest) or ids != [r["id"] for r in report["cases"]]):
        raise ValueError("expected the complete written run in manifest order")
    rows = []
    for case, source in zip(cases, report["cases"]):
        for role in ("input", "reference_visual"):
            info = case["files"][role]
            if not digest(data / info["path"]) == info["sha256"] == source["input_sha256"][role]:
                raise ValueError(f"{role} hash mismatch for {case['id']}")
        row = dict(id=case["id"], input_sha256=source["input_sha256"])
        if "desktop_sha256" in source:
            row["desktop_sha256"] = source["desktop_sha256"]
        rows.append(row)
        path = run / (case["id"] + ".musicxml")
        if "prediction_sha256" in source:
            if digest(path) != source["prediction_sha256"]:
                raise ValueError(f"prediction hash mismatch for {case['id']}")
            row["prediction_sha256"] = source["prediction_sha256"]
        if "failure" in source:
            row["failure"] = source["failure"]
            continue
        if "prediction_sha256" not in row:
            raise ValueError("missing prediction hash")
        ref = data / case["files"]["reference_visual"]["path"]
        try:
            row.update(compare(read_timeline(ref.read_bytes()), read_timeline(path.read_bytes())))
        except ValueError as error:
            row["failure"] = str(error)
    return dict(manifest_sha256=digest(manifest), written_results_sha256=digest(results),
                scorer_sha256=digest(Path(__file__)), parser_sha256=digest(Path(__file__).with_name("written_score.py")),
                summary=summary(rows), cases=rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("manifest", "data-dir", "written-dir", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    args = parser.parse_args()
    result = evaluate(args.manifest, args.data_dir, args.written_dir)
    with args.output.open("x") as output:
        json.dump(result, output, indent=2)
        output.write("\n")
    print(json.dumps(result["summary"], indent=2))
    if result["summary"]["failures"]:
        raise SystemExit("incomplete coverage")


if __name__ == "__main__":
    main()
