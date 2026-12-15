"""Score decoded pulses and inferred barlines against ASAP performance annotations."""

import argparse
from bisect import bisect_left
import json
import math
from pathlib import Path
import subprocess

from beat_quality import digest, match


def pulses(num, den):
    """Use dotted pulses for compound meters, including 6/4 and 12/16."""
    if not isinstance(num, int) or not isinstance(den, int) or num <= 0 or den not in (1, 2, 4, 8, 16, 32, 64):
        raise ValueError("unsupported meter")
    return num // 3 if num >= 6 and num % 3 == 0 and den >= 4 else num


def annotations(lines):
    """Read ASAP beat timestamps. bR has unknown metrical position, not a downbeat."""
    beats, downbeats, changes, irregular = [], [], [], []
    previous = None
    for line in lines:
        start, end, label = line.split()
        fields = label.split(",")
        time = float(start)
        if (not math.isfinite(time) or time < 0 or time != float(end)
                or (beats and time <= beats[-1]) or fields[0] not in ("b", "db", "bR")):
            raise ValueError("invalid ASAP beat annotation")
        if fields[0] == "bR":
            irregular.append(time)
        if len(fields) > 1 and fields[1]:
            num, den = map(int, fields[1].split("/"))
            pulses(num, den)
            if not changes or changes[-1][1:] != (num, den):
                if changes:
                    if fields[0] != "db" or previous is None:
                        raise ValueError("expected a downbeat at a meter change")
                    uncertain = irregular and irregular[-1] >= beats[previous]
                    if len(beats) - previous != pulses(*changes[-1][1:]) and not uncertain:
                        raise ValueError("meter change outside a complete annotated bar")
                changes.append((time, num, den))
        if fields[0] == "db":
            previous = len(beats)
            downbeats.append(time)
        beats.append(time)
    if not changes or not downbeats or changes[0][0] > downbeats[0]:
        raise ValueError("expected a meter at the first downbeat")
    return dict(beats=beats, downbeats=downbeats, meter=changes[0][1:],
                changes=changes, irregular=irregular)


def _timeline(grid, until):
    """Integrate the 480-tick grid, retaining the exact time of each meter change."""
    tempos, signatures = grid["tempos"], grid["signatures"]
    if (not math.isfinite(until) or not tempos or not signatures or tempos[0][0] or signatures[0][0]
            or not math.isfinite(grid["start_seconds"]) or not isinstance(grid["pickup_ticks"], int)
            or grid["pickup_ticks"] < 0
            or any(not math.isfinite(bpm) or bpm <= 0 for _, bpm in tempos)
            or any(not math.isfinite(r[0]) for rows in (tempos, signatures) for r in rows)
            or any(b[0] <= a[0] for rows in (tempos, signatures) for a, b in zip(rows, rows[1:]))):
        raise ValueError("invalid notation timeline")
    elapsed = grid["start_seconds"]
    beats, downbeats, changes = [], [], []
    segment = meter = 0
    bar = grid["pickup_ticks"]
    tick = None
    for i, (at, num, den) in enumerate(signatures):
        pulses(num, den)
        if i:
            prev, n, d = signatures[i - 1]
            origin = prev if i > 1 else bar
            if at < origin or (at - origin) % (n * 1920 // d):
                raise ValueError("meter change outside a bar boundary")
    while True:
        if tick == bar and meter + 1 < len(signatures) and signatures[meter + 1][0] == bar:
            meter += 1
        _, num, den = signatures[meter]
        unit = num * 1920 // den // pulses(num, den)
        if tick is None:
            tick = bar % unit
        while segment + 1 < len(tempos) and tempos[segment + 1][0] <= tick:
            elapsed += (tempos[segment + 1][0] - tempos[segment][0]) / 8 / tempos[segment][1]
            segment += 1
        time = elapsed + (tick - tempos[segment][0]) / 8 / tempos[segment][1]
        if not math.isfinite(time):
            raise ValueError("non-finite grid time")
        if time > until + 1e-9:
            break
        if not changes or changes[-1][1:] != (num, den):
            changes.append((time, num, den))
        if time >= 0:
            beats.append(time)
            if tick == bar:
                downbeats.append(time)
        if tick == bar:
            bar += num * 1920 // den
        tick += unit
    return {"beats": beats, "downbeats": downbeats}, changes


def grid_times(grid, until):
    """Return beats and downbeats on the original performance clock."""
    return _timeline(grid, until)[0]


def _structure(reference, grid, played, until):
    down = [t for t in reference["downbeats"] if t <= until]
    predicted = played["downbeats"]
    uncertain = reference.get("irregular", [])
    changes = reference.get("changes") or [(0, *reference["meter"])]
    elapsed = grid["start_seconds"]
    segment = signature = 0

    def position(time):
        # Calls are chronological, including across the skipped bars.
        nonlocal elapsed, segment
        tempos = grid["tempos"]
        tick, bpm = tempos[segment]
        while segment + 1 < len(tempos):
            next_tick, next_bpm = tempos[segment + 1]
            boundary = elapsed + (next_tick - tick) / 8 / bpm
            if boundary >= time:
                break
            segment += 1
            elapsed, tick, bpm = boundary, next_tick, next_bpm
        return tick / 480 + (time - elapsed) * bpm / 60

    actual = expected = 0.0
    bars = correct = longest = run = 0
    for start, end in zip(down, down[1:]):
        if bisect_left(uncertain, end) > bisect_left(uncertain, start):
            run = 0
            continue
        while signature + 1 < len(changes) and changes[signature + 1][0] <= start:
            signature += 1
        _, num, den = changes[signature]
        bars += 1
        expected += num * 4 / den
        left = position(start)
        actual += position(end) - left
        i = bisect_left(predicted, start - 0.07)
        if (i + 1 < len(predicted) and abs(predicted[i] - start) <= 0.07
                and abs(predicted[i + 1] - end) <= 0.07):
            correct += 1
            run += 1
            longest = max(run, longest)
        else:
            run = 0
    span = dict(bars=bars, reference_quarters=expected, grid_quarters=actual,
                ratio=actual / expected if bars else None)
    structure = dict(first_downbeat_error_seconds=predicted[0] - down[0] if predicted and down else None,
                     bar_count_error=max(0, len(predicted) - 1) - max(0, len(down) - 1),
                     skipped_bars=max(0, len(down) - 1) - bars,
                     consecutive_boundary_rate=correct / bars if bars else None, longest_run=longest)
    return span, structure


def bar_scale(reference, grid, until):
    """Measure the written span of complete, unambiguous annotated bars."""
    return _structure(reference, grid, grid_times(grid, until), until)[0]


def score(reference, prediction):
    """Compare all stages through the last attack plus 70 ms."""
    until = prediction["last_attack_seconds"] + 0.07
    played, changes = _timeline(prediction, until)
    expected = [row for row in reference["changes"] if row[0] <= until]
    result = dict(until_seconds=until, reference_meter=reference["meter"], reference_changes=expected,
                  signatures=prediction["signatures"], pickup_ticks=prediction["pickup_ticks"],
                  uncertain_beats=sum(t <= until for t in reference["irregular"]))
    # Initial meter and opening phase are independent. Later changes require
    # the correct new signature and the correct time, even for a return to A.
    result["meter_match"] = bool(expected) and len(changes) == len(expected) and all(
        a[1:] == b[1:] and (i == 0 or abs(a[0] - b[0]) <= 0.07)
        for i, (a, b) in enumerate(zip(expected, changes)))
    result["changes"] = match([a[0] for a in expected[1:]], [a[0] for a in changes[1:]])
    for name in ("raw", "adaptive", "meter", "guarded", "grid"):
        stage = played if name == "grid" else prediction[name]
        result[name] = {
            key: match([t for t in reference[key] if t <= until], [t for t in stage[key] if t <= until])
            for key in ("beats", "downbeats")
        }
    result["bar_scale"], result["structure"] = _structure(reference, prediction, played, until)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("probe", "manifest", "data-dir", "activations", "output"):
        parser.add_argument("--" + key, type=Path, required=True)
    args = parser.parse_args()
    cases = [case for case in json.loads(args.manifest.read_text())
             if case.get("midiNotation", {}).get("beatSource") == "beat-this"]
    if not cases or len({c["id"] for c in cases}) != len(cases):
        parser.error("expected unique Beat This! cases")
    rows = []
    for case in cases:
        paths = {}
        for role in ("input", "annotations"):
            info = case["files"][role]
            path = args.data_dir / info["path"]
            if digest(path) != info["sha256"]:
                raise ValueError(f"{role} SHA-256 mismatch: {path}")
            paths[role] = path
        raw = args.activations / (case["id"] + ".json")
        prediction = json.loads(subprocess.check_output([args.probe, paths["input"], raw]))
        result = score(annotations(paths["annotations"].read_text().splitlines()), prediction)
        rows.append({"id": case["id"], "activations_sha256": digest(raw),
                     "input_sha256": {role: case["files"][role]["sha256"] for role in paths}, **result})
    with args.output.open("x", encoding="utf-8") as output:
        json.dump({"manifest_sha256": digest(args.manifest), "probe_sha256": digest(args.probe),
                   "scorer_sha256": digest(Path(__file__)), "matcher_sha256": digest(Path(__file__).with_name("beat_quality.py")),
                   "tolerance_seconds": 0.07, "cases": rows}, output, indent=2)
        output.write("\n")


if __name__ == "__main__":
    main()
