"""Score decoded pulses and inferred barlines against constant-meter ASAP performance annotations."""

import argparse
import json
import math
from pathlib import Path
import subprocess

from beat_quality import digest, match


def annotations(lines):
    """Read beat markers and the explicitly annotated meter, including opening pickups."""
    beats, downbeats, meters = [], [], set()
    for line in lines:
        start, end, label = line.split()
        fields = label.split(",")
        time = float(start)
        if (not math.isfinite(time) or time < 0 or time != float(end)
                or (beats and time <= beats[-1]) or fields[0] not in ("b", "db")):
            raise ValueError("invalid ASAP beat annotation")
        beats.append(time)
        if fields[0] == "db":
            downbeats.append(time)
        if len(fields) > 1 and fields[1]:
            num, den = map(int, fields[1].split("/"))
            if num <= 0 or den <= 0:
                raise ValueError("invalid meter")
            meters.add((num, den))
    if len(meters) != 1 or not downbeats:
        raise ValueError("expected downbeats in one annotated meter")
    return {"beats": beats, "downbeats": downbeats, "meter": meters.pop()}


def grid_times(grid, until):
    """Integrate the inferred 480-tick tempo map on the source clock, without aligning to labels."""
    tempos = grid["tempos"]
    signatures = grid["signatures"]
    if (not math.isfinite(until) or not tempos or not signatures or tempos[0][0] or signatures[0][0]
            or any(not math.isfinite(bpm) or bpm <= 0 for _, bpm in tempos)
            or any(b[0] <= a[0] for rows in (tempos, signatures) for a, b in zip(rows, rows[1:]))):
        raise ValueError("invalid notation timeline")
    elapsed = grid["start_seconds"]
    beats, downbeats = [], []
    segment = meter = 0
    bar = grid["pickup_ticks"]
    tick = None
    seconds_per_tick = 60 / 480
    while True:
        if tick == bar and meter + 1 < len(signatures) and signatures[meter + 1][0] == bar:
            meter += 1
        _, num, den = signatures[meter]
        if den not in (4, 8) or num <= 0:
            raise ValueError("unsupported grid meter")
        unit = 720 if den == 8 and num >= 6 and num % 3 == 0 else 1920 // den
        if tick is None:
            tick = bar % unit
        if meter + 1 < len(signatures) and signatures[meter + 1][0] < tick:
            raise ValueError("meter change outside a bar boundary")
        while segment + 1 < len(tempos) and tempos[segment + 1][0] <= tick:
            elapsed += (tempos[segment + 1][0] - tempos[segment][0]) * seconds_per_tick / tempos[segment][1]
            segment += 1
        time = elapsed + (tick - tempos[segment][0]) * seconds_per_tick / tempos[segment][1]
        if not math.isfinite(time):
            raise ValueError("non-finite grid time")
        if time > until + 1e-9:
            break
        if time >= 0:
            beats.append(time)
            if tick == bar:
                downbeats.append(time)
        if tick == bar:
            bar += num * 1920 // den
        tick += unit
    return {"beats": beats, "downbeats": downbeats}


def bar_scale(reference, grid, until):
    """Measure notation quarters across complete annotated bars on the performance clock."""
    downbeats = [t for t in reference["downbeats"] if t <= until]
    bars = max(0, len(downbeats) - 1)
    num, den = reference["meter"]
    expected = bars * num * 4 / den

    def position(time):
        # Invert the piecewise tempo map. Extend the opening tempo if
        # the annotated first downbeat precedes the predicted grid.
        elapsed = grid["start_seconds"]
        tick, bpm = grid["tempos"][0]
        for next_tick, next_bpm in grid["tempos"][1:]:
            boundary = elapsed + (next_tick - tick) / 480 * 60 / bpm
            if boundary >= time:
                break
            elapsed, tick, bpm = boundary, next_tick, next_bpm
        return tick / 480 + (time - elapsed) * bpm / 60

    actual = position(downbeats[-1]) - position(downbeats[0]) if bars else 0
    return {"bars": bars, "reference_quarters": expected, "grid_quarters": actual,
            "ratio": actual / expected if bars else None}


def score(reference, prediction):
    """Compare all stages within the same window through the last attack plus 70 ms."""
    until = prediction["last_attack_seconds"] + 0.07
    result = {"until_seconds": until, "reference_meter": reference["meter"],
              "signatures": prediction["signatures"], "pickup_ticks": prediction["pickup_ticks"],
              "meter_match": all(tuple(s[1:]) == reference["meter"] for s in prediction["signatures"])}
    for name in ("raw", "adaptive", "meter", "guarded", "grid"):
        stage = grid_times(prediction, until) if name == "grid" else prediction[name]
        result[name] = {
            key: match([t for t in reference[key] if t <= until], [t for t in stage[key] if t <= until])
            for key in ("beats", "downbeats")
        }
    result["bar_scale"] = bar_scale(reference, prediction, until)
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
