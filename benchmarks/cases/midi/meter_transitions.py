"""Prepare independent changing-meter performances and replay them as a separate cohort."""

import argparse
from contextlib import closing
from bisect import bisect_left
from collections import defaultdict
from fractions import Fraction
import hashlib
from io import BytesIO
import json
from pathlib import Path
import sqlite3
import statistics
import xml.etree.ElementTree as ET
import zipfile

import mido

from beat_quality import digest
from meter_corpus import Case, additions, historical, validate
from meter_panel import capture, replay
from performance_meter import annotations, pulses

CATALOG = Path(__file__).with_name("meter-transitions.json")


def sha(blob):
    return hashlib.sha256(blob).hexdigest()


def cases(catalog):
    """Keep repeated sources and previously inspected performances out of the panel."""
    result = []
    for item in catalog["cases"]:
        name = item["work"] + "/" + item["title"] + ".mid"
        files = {k: {"sha256": item[k]} for k in ("input", "annotations")}
        result.append(Case("validation", item["source"], name, files))
    if (len({r.work for r in result}) != len(result)
            or len({r["title"] for r in catalog["cases"]}) != len(result)):
        raise ValueError("expected one take per work")
    known = [*historical(), *additions()]
    prior = {f["sha256"] for r in known for f in r.files.values()}
    validate([*known, *result])
    for item in catalog["cases"]:
        if prior.intersection([item["input"], item["annotations"], *item.get("source_hashes", {}).values()]):
            raise ValueError("source overlaps a previous panel")
    return result


def jazz(db, melid):
    """Retain performed note times at 44.1 kHz without exposing meter or tempo labels."""
    beats = db.execute("SELECT bar,beat,onset,signature FROM beats WHERE melid=? ORDER BY onset",
                       (melid,)).fetchall()
    notes = db.execute("SELECT bar,beat,onset,pitch,duration,num,denom FROM melody "
                       "WHERE melid=? ORDER BY onset,eventid", (melid,)).fetchall()
    # Upbeats before the first numbered bar inherit its meter.
    signature = next(row[3] for row in beats if row[3])
    positions, marks = {}, []
    for index, (bar, beat, time, change) in enumerate(beats):
        if index:
            last_bar, last_beat = beats[index - 1][:2]
            count = int(signature.split("/")[0])
            expected = (last_bar + 1, 1) if last_beat == count else (last_bar, last_beat + 1)
            if (bar, beat) != expected:
                raise ValueError("inconsistent bar or beat numbering")
        if change:
            if beat != 1:
                raise ValueError("signature outside a downbeat")
            signature = change
        n, d = map(int, signature.split("/"))
        if d != 4 or not 1 <= beat <= n:
            raise ValueError("unexpected jazz beat unit")
        positions[bar, beat] = (n, d)
        label = "db" if beat == 1 else "b"
        marks.append((time, label + ("," + signature if change or not index else "")))
    events = []
    for bar, beat, onset, pitch, duration, n, d in notes:
        if positions.get((bar, beat)) != (n, d) or pitch != int(pitch):
            raise ValueError("jazz note disagrees with beat annotation")
        start, end = round(onset * 44100), round((onset + duration) * 44100)
        if start >= end:
            raise ValueError("invalid performed duration")
        events.extend([(start, int(pitch), 80), (end, int(pitch), 0)])
    # Fixed velocity avoids fabricating dynamic accents from recording loudness.
    midi = mido.MidiFile(type=0, ticks_per_beat=22050)
    track = midi.add_track()
    previous = 0
    for tick, pitch, velocity in sorted(events):
        track.append(mido.Message("note_on" if velocity else "note_off", note=pitch,
                                  velocity=velocity, time=tick - previous))
        previous = tick
    output = BytesIO()
    midi.save(file=output)
    return output.getvalue(), marks


def timeline(blob):
    """Index pitch attacks on both clocks and extract the score signature sequence."""
    midi = mido.MidiFile(file=BytesIO(blob))
    tempo, tick, seconds = 500000, 0, 0.0
    meters, attacks = [], defaultdict(list)
    for msg in mido.merge_tracks(midi.tracks):
        tick += msg.time
        seconds += mido.tick2second(msg.time, midi.ticks_per_beat, tempo)
        if msg.type == "set_tempo":
            tempo = msg.tempo
        elif msg.type == "time_signature":
            signature = msg.numerator, msg.denominator
            if not meters or meters[-1][1:] != signature:
                meters.append((Fraction(tick, midi.ticks_per_beat), *signature))
        elif msg.type == "note_on" and msg.velocity:
            attacks[msg.note].append((round(seconds, 6), Fraction(tick, midi.ticks_per_beat)))
    return meters, attacks


def check_measures(blob, meters):
    """Require the same signature at the same bar in MusicXML and score MIDI."""
    if blob.startswith(b"PK"):
        with zipfile.ZipFile(BytesIO(blob)) as archive:
            name, = [s for s in archive.namelist() if s.endswith(("xml", "musicxml"))
                     and not s.startswith("META-INF/")]
            blob = archive.read(name)
    changes = []
    part = ET.fromstring(blob).find("part")
    for index, measure in enumerate(part.findall("measure")):
        for time in measure.iter("time"):
            signature = int(time.findtext("beats")), int(time.findtext("beat-type"))
            if not changes or changes[-1][1:] != signature:
                changes.append((index, *signature))
    if not changes or changes[0][0] or [r[1:] for r in changes] != [r[1:] for r in meters]:
        raise ValueError("score signatures disagree")
    for j, ((start, n, d), after) in enumerate(zip(meters, meters[1:])):
        if (after[0] - start) * d != (changes[j + 1][0] - changes[j][0]) * 4 * n:
            raise ValueError("score change positions disagree")


def aligned_onsets(score, played, pairs):
    """Verify same-pitch raw matches on both MIDI clocks within export rounding."""
    def lookup(index, pitch, time):
        events = index.get(int(pitch), [])
        i = bisect_left(events, (time,))
        best = min(events[max(0, i - 1):i + 1], key=lambda e: abs(e[0] - time), default=None)
        return best if best and abs(best[0] - time) <= 0.001 else None

    points = defaultdict(list)
    keys = ("score_idx", "perf_idx", "score_pitch", "perf_pitch", "score_times", "perf_times")
    used_score, used_played = set(), set()
    for si, pi, sp, pp, st, pt in zip(*(pairs[k] for k in keys), strict=True):
        if min(si, pi) < 0 or sp != pp:
            continue
        left = lookup(score, sp, st[0])
        right = lookup(played, pp, pt[0])
        if left is None or right is None:
            continue
        if si in used_score or pi in used_played:
            raise ValueError("duplicate note alignment")
        used_score.add(si)
        used_played.add(pi)
        points[left[1]].append(right[0])
    if len(used_score) < 0.94 * max(sum(map(len, score.values())), sum(map(len, played.values()))):
        raise ValueError("insufficient note alignment")
    return points


def piano(blobs):
    """Project score beats to performed seconds. Never interpolate a meter change."""
    import numpy as np

    meters, score = timeline(blobs["mid"])
    embedded, played = timeline(blobs["perf"])
    if len(embedded) > 1 or len(meters) < 2 or meters[0][0] != 0:
        raise ValueError("unexpected meter metadata")
    check_measures(blobs["mxl"], meters)
    with np.load(BytesIO(blobs["npz"]), allow_pickle=False) as pairs:
        points = aligned_onsets(score, played, pairs)
    for q, _, _ in meters[1:]:
        if q not in points or max(points[q]) - min(points[q]) > 0.070:
            raise ValueError("missing or ambiguous change onset")
    x = sorted(points)
    if not x or x[0] != 0:
        raise ValueError("missing opening anchor")
    xp = list(map(float, x))
    yp = [statistics.median(points[q]) for q in x]
    marks, direct = [], 0
    for j, (q, n, d) in enumerate(meters):
        count = pulses(n, d)
        unit = Fraction(n * 4, d * count)
        beat = 0
        while q <= x[-1] and (j + 1 == len(meters) or q < meters[j + 1][0]):
            sec = float(np.interp(float(q), xp, yp))
            label = "db" if beat % count == 0 else "b"
            marks.append((sec, label + (f",{n}/{d}" if beat == 0 else "")))
            direct += int(q in points)
            q += unit
            beat += 1
    if direct < 0.7 * len(marks):
        raise ValueError("insufficient direct beat anchors")
    return blobs["perf"], marks


def prepare(catalog, root, output):
    """Materialize only verified source data and keep the labels outside the MIDI."""
    import pyarrow.parquet as pq

    database = root / "wjazzd.db"
    if digest(database) != catalog["wjazzd_sha256"]:
        raise ValueError("WJazzD hash mismatch")
    db = sqlite3.connect(database.resolve().as_uri() + "?mode=ro", uri=True)
    with closing(db):
        for item in catalog["cases"]:
            if item["source"] == "wjazzd":
                midi, marks = jazz(db, item["melid"])
            else:
                # Original transcription and raw alignment only. Refined files can
                # contain interpolated notes and leak information from the score.
                columns = ["score_xml_bytes", "score_midi_bytes", "performance_midi_bytes",
                           "raw_alignment_bytes"]
                file = pq.ParquetFile(root / item["shard"])
                row = file.read_row_group(item["group"], columns=columns).slice(item["index"], 1)
                blobs = {ext: row[name][0].as_py()
                         for ext, name in zip(("mxl", "mid", "perf", "npz"), columns)}
                if {k: sha(v) for k, v in blobs.items()} != item["source_hashes"]:
                    raise ValueError("PianoCoRe source mismatch")
                midi, marks = piano(blobs)
            labels = "".join(f"{t:.7f} {t:.7f} {mark}\n" for t, mark in marks).encode()
            if len(annotations(labels.decode().splitlines())["changes"]) < 2:
                raise ValueError("no meter change")
            if (sha(midi), sha(labels)) != (item["input"], item["annotations"]):
                raise ValueError(f'{item["work"]}: derived file mismatch')
            folder = output / item["input"]
            folder.mkdir(parents=True, exist_ok=True)
            for name, blob in [("input.mid", midi), ("beats.txt", labels)]:
                dest = folder / name
                if dest.exists() and dest.read_bytes() == blob:
                    continue
                with dest.open("xb") as stream:
                    stream.write(blob)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data-dir", type=Path, required=True)
    for key in ("cache", "model", "audio", "output"):
        parser.add_argument("--" + key, type=Path)
    modes = parser.add_mutually_exclusive_group(required=True)
    for key in ("prepare", "capture", "probe"):
        modes.add_argument("--" + key, type=Path)
    args = parser.parse_args()
    catalog = json.loads(CATALOG.read_bytes())
    selected = cases(catalog)
    args.split = "transitions"
    if args.prepare:
        prepare(catalog, args.prepare, args.data_dir)
    elif args.capture and args.cache and args.model and args.audio:
        capture(args, selected)
    elif args.probe and args.cache and args.output:
        replay(args, selected)
    else:
        parser.error("capture needs cache, model and audio. Replay needs cache and output.")


if __name__ == "__main__":
    main()
