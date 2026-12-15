"""Capture or replay one work-disjoint meter panel. Inputs never include labels."""

import argparse
from collections import defaultdict
from fractions import Fraction
import hashlib
import json
from pathlib import Path
from statistics import mean
import subprocess
import sys
from xml.etree.ElementTree import ParseError

from bar_quality import compare
from beat_quality import digest, match
from meter_corpus import ROOT, SPLITS, panel
from performance_meter import annotations, grid_times, score
from written_score import read_timeline

sys.path.insert(0, str(ROOT.parents[1] / "pipeline"))
from metrics import read_midi


def files_hash(root):
    """Fingerprint the sound bank including catalog and relative sample names."""
    return {str(p.relative_to(root)): digest(p) for p in sorted(root.rglob("*")) if p.is_file()}


def capture(args, cases):
    """Write an immutable cache with model, audio, renderer and MIDI provenance."""
    metadata = dict(split=args.split, renderer=digest(args.capture), audio=files_hash(args.audio),
                    models={f: digest(args.model / f) for f in ("logmel.onnx", "beat_this_final0.onnx")})
    args.cache.mkdir(parents=True)
    metadata["cases"] = {}
    for case in cases:
        paths = case.materialize(args.data_dir)
        out = args.cache / (case.sha + ".json")
        run = subprocess.run([args.capture, paths["input"], args.audio, args.model, out],
                             stderr=subprocess.PIPE, text=True)
        if run.returncode:
            row = {"failure": run.stderr.strip() or f"capture exit {run.returncode}"}
        else:
            row = {"sha256": digest(out)}
        metadata["cases"][case.sha] = row
        (args.cache / "captures.json").write_text(json.dumps(metadata, indent=2))
    if any("failure" in r for r in metadata["cases"].values()):
        raise SystemExit("incomplete captures, see captures.json")


def pop_score(lines, prediction):
    """Use POP909 timestamp and grouping columns without inferring a written denominator."""
    beats, groups = [], []
    for line in lines:
        t, group, pair = map(float, line.split())
        if group not in (0, 1) or pair not in (0, 1):
            raise ValueError("invalid POP909 group flag")
        beats.append(t)
        if group:
            groups.append(t)
    if not groups:
        raise ValueError("no POP909 groups")
    until = prediction["last_attack_seconds"] + 0.07
    played = grid_times(prediction, until)
    return dict(beat=match([t for t in beats if t <= until], played["beats"])["f1"],
                group=match([t for t in groups if t <= until], played["downbeats"])["f1"])


def reference_midi(reference, notes):
    """Exact pitches and onsets. Allow one source tick of release rounding."""
    midi = read_midi(reference)
    expected = midi["notes"]
    if not expected:
        raise ValueError("empty reference MIDI")
    tolerance = Fraction(1, midi["ppqn"])

    def spans(items):
        groups = defaultdict(list)
        for n in items:
            groups[n.pitch, n.start].append(n.duration)
        return groups

    # Match sorted unison lengths monotonically to avoid reusing a release.
    actual = spans(notes)
    matches = 0
    for key, durations in spans(expected).items():
        candidates = iter(sorted(actual[key]))
        value = next(candidates, None)
        for duration in sorted(durations):
            while value is not None and value < duration - tolerance:
                value = next(candidates, None)
            if value is not None and value <= duration + tolerance:
                matches += 1
                value = next(candidates, None)
    return 2 * matches / (len(expected) + len(notes))


def written(row, paths, xml):
    """Keep independent failures separate. Never use one score to fill the other."""
    try:
        output = read_timeline(xml)
    except (ParseError, ValueError) as error:
        row["writer_failure"] = str(error)
        return
    try:
        row["metrics"]["score_midi"] = reference_midi(paths["reference_midi"], output[0])
    except (ValueError, EOFError, OSError) as error:
        row["midi_failure"] = str(error)
    try:
        ref = read_timeline(paths["reference_visual"].read_bytes())
        result = compare(ref, output)
    except (ParseError, ValueError) as error:
        row["xml_failure"] = str(error)
        return
    ordered = result["ordered"]
    row["metrics"].update(rhythm=ordered["rhythm_f1"], pitch_rhythm=ordered["pitch_rhythm_f1"],
                          exact=ordered["exact_rhythm_rate"], edits=ordered["note_edits_per_100"])
    first = ref[1][0]
    if first.meter:
        n, d = first.meter
        if 0 < first.length <= 4 * n / d:
            ticks = first.length * 480 if first.length < 4 * n / d else 0
            row["reference_pickup_ticks"] = float(ticks)
            row["metrics"]["pickup"] = row["pickup_ticks"] == ticks


def evaluate(case, paths, probe, peaks):
    """Read references only after predicting the performance timeline."""
    raw = subprocess.run([probe, paths["input"], peaks], capture_output=True)
    if raw.returncode:
        return {"failure": raw.stderr.decode().strip() or f"probe exit {raw.returncode}"}
    grid = json.loads(raw.stdout)
    lines = paths["annotations"].read_text().splitlines()
    row = dict(signatures=grid["signatures"], pickup_ticks=grid["pickup_ticks"], metrics={})
    if case.panel == "pop909":
        row["metrics"] = pop_score(lines, grid)
        return row
    ref = annotations(lines)
    scores = score(ref, grid)
    row["scores"] = scores
    structure = scores["structure"]
    error = structure["first_downbeat_error_seconds"]
    ratio = scores["bar_scale"]["ratio"]
    row["metrics"].update(beat=scores["grid"]["beats"]["f1"],
                          downbeat=scores["grid"]["downbeats"]["f1"],
                          meter=scores["meter_match"], changes=scores["changes"]["f1"],
                          opening=error is not None and abs(error) <= 0.07,
                          boundaries=structure["consecutive_boundary_rate"],
                          scale=None if ratio is None else 0.9 <= ratio <= 1.1)
    if case.pickup is not None:
        row["reference_pickup_ticks"] = case.pickup
        row["metrics"]["pickup"] = case.pickup == grid["pickup_ticks"]
    if "reference_visual" in paths:
        result = subprocess.run([probe, paths["input"], peaks, "--musicxml"], capture_output=True)
        if result.returncode:
            row["writer_failure"] = result.stderr.decode().strip() or f"writer exit {result.returncode}"
        else:
            row["prediction_sha256"] = hashlib.sha256(result.stdout).hexdigest()
            written(row, paths, result.stdout)
    return row


def summarize(rows):
    """Average takes within a work before averaging works, independently per metric."""
    values = defaultdict(lambda: defaultdict(list))
    for row in rows:
        for key, value in row.get("metrics", {}).items():
            if value is not None:
                values[key][row["work"]].append(value)
    result = {}
    for key, groups in values.items():
        means = {work: mean(scores) for work, scores in groups.items()}
        result[key] = dict(works=len(groups), cases=sum(map(len, groups.values())),
                           mean=mean(means.values()))
    return dict(cases=len(rows), works=len({r["work"] for r in rows}),
                failures=sum("failure" in r for r in rows), metrics=result)


def replay(args, cases):
    cache_file = args.cache / "captures.json"
    cache = json.loads(cache_file.read_bytes())
    if args.output.exists():
        raise FileExistsError(args.output)
    if cache["split"] != args.split or set(cache["cases"]) != {c.sha for c in cases}:
        raise ValueError("capture split or case set mismatch")
    rows = []
    for case in cases:
        paths = case.materialize(args.data_dir)
        peak = args.cache / (case.sha + ".json")
        record = cache["cases"][case.sha]
        row = dict(source=case.source, work=case.work, panel=case.panel,
                   hashes={role: info["sha256"] for role, info in case.files.items()})
        if "failure" in record:
            row["failure"] = record["failure"]
        else:
            if digest(peak) != record["sha256"]:
                raise ValueError(f"{case.source}: activation hash mismatch")
            row["activations_sha256"] = record["sha256"]
            row.update(evaluate(case, paths, args.probe, peak))
        rows.append(row)
    files = [Path(__file__), ROOT / "meter-panel.csv", ROOT.parents[1] / "pipeline/metrics.py",
             *(ROOT / (f + ".py") for f in ("meter_controls", "meter_corpus", "performance_meter",
                                          "beat_quality", "written_score", "bar_quality"))]
    report = dict(split=args.split, captures_sha256=digest(cache_file), probe_sha256=digest(args.probe),
                  scorer_sha256={f.name: digest(f) for f in files}, cases=rows,
                  summary={k: summarize([r for r in rows if r["panel"] == k])
                           for k in sorted({r["panel"] for r in rows})})
    if args.split == "development":
        report["summary"]["all-asap"] = summarize(rows)
    with args.output.open("x", encoding="utf-8") as out:
        json.dump(report, out, indent=2, allow_nan=False)
    if any(any(key.endswith("failure") for key in row) for row in rows):
        raise SystemExit(f"incomplete coverage, see {args.output}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--split", choices=SPLITS, required=True)
    parser.add_argument("--data-dir", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--capture", type=Path)
    mode.add_argument("--probe", type=Path)
    for key in ("model", "audio", "output"):
        parser.add_argument("--" + key, type=Path)
    args = parser.parse_args()
    cases = panel(args.split)
    if args.capture:
        if not args.model or not args.audio:
            parser.error("capture requires --model and --audio")
        capture(args, cases)
    else:
        if not args.output:
            parser.error("replay requires --output")
        replay(args, cases)


if __name__ == "__main__":
    main()
