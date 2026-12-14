"""Prepare the public and private study banks without overwriting frozen samples."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import random
import secrets
import shutil
import subprocess
import sys
import tempfile

import mido
from PIL import Image, ImageFilter
from generate import digest, write_wave
from sampler import render
from studies import GROUPS, PROGRAM, attacks, create, notation
from validate import validate

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "benchmarks/pipeline"))
from metrics import read_midi

DATA = ROOT / "benchmarks/dataset/data"
RATE = 44100


def midi(parts, events, path, score=None, pedal=False):
    output = mido.MidiFile(ticks_per_beat=480)
    for part, name in enumerate(parts):
        channel = 9 if name == "drums" else part
        track = output.add_track(name)
        track.append(mido.Message("program_change", channel=channel, program=PROGRAM[name]))
        messages = []
        if part == 0 and score:
            tick = 0
            for i, meter in enumerate(score["bars"]):
                if not i or meter != score["bars"][i - 1]:
                    messages.append(
                        (
                            tick,
                            -2,
                            mido.MetaMessage("time_signature", numerator=meter[0], denominator=meter[1]),
                        )
                    )
                    messages.append(
                        (tick, -1, mido.MetaMessage("set_tempo", tempo=500000 if not i else 666667))
                    )
                tick += 240 if not i and score["pickup"] else meter[0] * 1920 // meter[1]
        if pedal:
            for tick in range(0, max(e[1] for e in events), 1920):
                for delta, value in ((0, 127), (1820, 0)):
                    messages.append(
                        (
                            tick + delta,
                            -1,
                            mido.Message("control_change", control=64, value=value, channel=channel),
                        )
                    )
        for start, end, key, index, velocity in events:
            if index == part:
                for tick, on in ((start, 1), (end, 0)):
                    messages.append(
                        (
                            tick,
                            on,
                            mido.Message(
                                "note_on" if on else "note_off",
                                channel=channel,
                                note=key,
                                velocity=velocity if on else 0,
                            ),
                        )
                    )
        last = 0
        for tick, _, message in sorted(messages, key=lambda e: e[:2]):
            track.append(message.copy(time=tick - last))
            last = tick
    output.save(path)


def recording(score, written, directory, seed, sounds):
    rng = random.Random(seed)
    played = []
    for start, end, key, part, _ in written:
        onset = max(0, start + rng.randint(-15, 15) + round(0.001 * start))
        release = onset + round((end - start) * rng.uniform(0.74, 0.92))
        played.append((onset, release, key, part, rng.randint(60, 110)))
    midi(score["parts"], played, directory / "performance.mid", pedal=score["group"] == "expression")
    if score["group"] == "form":
        return []
    total = round((max(e[1] for e in played) / 960 + 0.35) * RATE)
    mix = [0.0] * total
    sources = []
    for part, instrument in enumerate(score["parts"]):
        timed = [
            (round(a / 960 * RATE), round(b / 960 * RATE), key, v) for a, b, key, p, v in played if p == part
        ]
        samples, source = render(timed, total, RATE, sounds, shutil.which("ffmpeg"), instrument)
        sources.append(source)
        for i, value in enumerate(samples):
            mix[i] += value / len(score["parts"])
    write_wave(directory / "clean.wav", mix, RATE)
    if score["group"] == "melody":
        write_wave(directory / "noise.wav", [x + rng.uniform(-0.005, 0.005) for x in mix], RATE)
        write_wave(
            directory / "room.wav",
            [x + (0.25 * mix[i - 4410] if i >= 4410 else 0) for i, x in enumerate(mix)],
            RATE,
        )
        end = sorted(played)[len(played) // 2][0]
        write_wave(directory / "crop.wav", mix[: round(end / 960 * RATE)], RATE)
        midi(
            score["parts"],
            [(s, min(b, end), k, p, v) for s, b, k, p, v in played if s < end],
            directory / "crop.mid",
        )
        offset = (total * 960 + RATE - 1) // RATE
        clip = mix + [0.0] * (round(offset / 960 * RATE) - total)
        write_wave(directory / "splice.wav", clip + mix, RATE)
        midi(
            score["parts"],
            played + [(s + offset, b + offset, k, p, v) for s, b, k, p, v in played],
            directory / "splice.mid",
        )
    return sources


def check(score, directory, written):
    expected = Counter((s, k) for s, _, k, _, _ in written)
    for name in ["written.mid", "score.midi"]:
        notes = read_midi(directory / name)["notes"]
        if Counter((round(n.start * 480), n.pitch) for n in notes) != expected:
            raise ValueError(f"{directory}: pitch or onset mismatch in {name}")
        if score["group"] not in ("expression", "kit") and Counter(
            (round(n.start * 480), round(n.duration * 480), n.pitch) for n in notes
        ) != Counter((s, b - s, k) for s, b, k, _, _ in written):
            raise ValueError(f"{directory}: duration mismatch in {name}")
    if score["group"] != "kit":
        sys.path.insert(0, str(ROOT / "benchmarks/cases/musicxml"))
        from audit import parse_xml

        events = parse_xml(directory / "score.musicxml")[0]
        if Counter((n[0], n[1] * 12, n[2] * 12) for n in events) != Counter(
            (p, e["start"], e["duration"]) for e in score["events"] for p in e["pitches"]
        ):
            raise ValueError("MusicXML differs from original events")


def make(directory, group, variant, seed, lily, sounds):
    directory.mkdir()
    score = create(group, variant, seed)
    ly, xml = notation(score)
    (directory / "score.ly").write_text(ly)
    xml.write(directory / "score.musicxml", encoding="utf-8", xml_declaration=True)
    (directory / "reference.json").write_text(json.dumps(score))
    written = [(s * 40, (s + d) * 40, p, i, 80) for s, d, p, i in attacks(score)]
    midi(score["parts"], written, directory / "written.mid", score)
    subprocess.run(
        [lily, "-dno-point-and-click", "-o", "score", "score.ly"],
        cwd=directory,
        check=True,
        env={**os.environ, "SOURCE_DATE_EPOCH": "946684800", "TZ": "UTC"},
    )
    check(score, directory, written)
    subprocess.run(["pdftoppm", "-png", "-r", "180", "score.pdf", "page"], cwd=directory, check=True)
    pages = sorted(directory.glob("page-*.png"))
    if len(pages) != (2 if group == "form" else 1):
        raise ValueError(f"unexpected page count {len(pages)}")
    if group == "melody":
        with Image.open(pages[0]) as image:
            image.filter(ImageFilter.GaussianBlur(1.1)).save(directory / "blur.png")
            image.rotate(1.7, expand=True, fillcolor="white").save(directory / "skew.png")
    sources = recording(score, written, directory, seed, sounds)
    return dict(
        id=directory.name,
        kind="synthetic",
        split="test" if variant == 3 else "development",
        source_groups=[directory.name],
        seed=seed,
        feature=group,
        parts=score["parts"],
        measure_numbers=[str(i + 1) for i in range(len(score["bars"]))],
        audio=sources,
        files={p.name: digest(p, directory.parent) for p in sorted(directory.iterdir())},
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sounds", required=True, type=Path)
    parser.add_argument("--engine", type=Path, default=ROOT / "vendor/lilypond/2.26.0-darwin-arm64")
    parser.add_argument("--private", action="store_true")
    args = parser.parse_args()
    if args.private:
        os.umask(0o077)
    dest = DATA / ("private" if args.private else "benchmark") / "studies-v1"
    dest.parent.mkdir(parents=True, exist_ok=True)
    if args.private and (dest.parent.is_symlink() or dest.parent.stat().st_mode & 0o077):
        parser.error("private data root must be owner-only")
    if dest.exists():
        parser.error("bank already exists")
    lily = args.engine.resolve() / "bin/lilypond"
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        root = Path(temp) / dest.name
        root.mkdir()
        cases = []
        for i, group in enumerate(GROUPS):
            for variant in [3] if args.private else range(3):
                name = f"{group}-{variant}"
                print(name, flush=True)
                seed = secrets.randbits(64) if args.private else 53410 + i * 10 + variant
                cases.append(make(root / name, group, variant, seed, lily, args.sounds.resolve()))
        files = [
            *Path(__file__).parent.glob("*.py"),
            lily,
            Path(shutil.which("pdftoppm")),
            Path(shutil.which("ffmpeg")),
        ]
        document = dict(
            version=1, cases=cases, tools={p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
        )
        validate(document, root)
        (root / "manifest.json").write_text(json.dumps(document, indent=2) + "\n")
        root.rename(dest)


if __name__ == "__main__":
    main()
