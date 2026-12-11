"""Generate original cross-route score and audio benchmark samples."""

import argparse
import hashlib
import json
import math
import os
import platform
import random
import struct
import subprocess
import sys
import wave
import xml.etree.ElementTree as ET
from pathlib import Path

import mido
from PIL import Image, ImageChops, ImageFilter, __version__ as pillow_version

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "dataset"))
from validate import validate
from score import create, lilypond as score_lilypond, musicxml as score_musicxml
from sampler import render as render_samples


def digest(path, root):
    return {"path": path.relative_to(root).as_posix(), "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}


def write_performance(timed, rate, path):
    midi = mido.MidiFile(ticks_per_beat=480)
    track = mido.MidiTrack()
    midi.tracks.append(track)
    track.append(mido.MetaMessage("set_tempo", tempo=500000))
    timeline = []
    for start, end, pitch in timed:
        timeline.extend(((round(start / rate * 960), 1, pitch), (round(end / rate * 960), 0, pitch)))
    last = 0
    for tick, on, pitch in sorted(timeline):
        track.append(mido.Message("note_on" if on else "note_off", note=pitch, velocity=64 if on else 0, time=tick - last))
        last = tick
    midi.save(path)


def write_wave(path, samples, rate):
    with wave.open(str(path), "wb") as output:
        output.setparams((1, 2, rate, len(samples), "NONE", "not compressed"))
        output.writeframes(b"".join(struct.pack("<h", max(-32768, min(32767, int(sample * 32767)))) for sample in samples))


def make_audio(score, directory, seed, sample_root=None, ffmpeg=None, instrument="piano"):
    """Render timed notes and retain the MIDI note-on and note-off events."""
    rng = random.Random(seed)
    rate = 16000
    total = int((score["beats"] * 4 * 0.5 + 0.5) * rate)
    samples = [0.0] * total
    timed = []
    for event in score["events"]:
        if event["rest"]:
            continue
        onset = ((event["measure"] - 1) * score["beats"] + event["onset_ticks"] / 4) * 0.5
        duration = event["duration_ticks"] / 4 * 0.5
        start = max(0, int((onset + rng.uniform(-0.015, 0.015)) * rate))
        end = min(total, start + int(duration * rng.uniform(0.80, 0.92) * rate))
        timed.append((start, end, event["pitch"]))
    timed.sort()
    previous = {}
    for index, (start, end, pitch) in enumerate(timed):
        if pitch in previous:
            prior = previous[pitch]
            old_start, old_end, _ = timed[prior]
            if old_end > start:
                timed[prior] = (old_start, start, pitch)
        previous[pitch] = index
    if sample_root is not None:
        samples, audio_metadata = render_samples(timed, total, rate, sample_root, ffmpeg, instrument)
    else:
        for start, end, pitch in timed:
            frequency = 440.0 * 2 ** ((pitch - 69) / 12)
            for offset in range(end - start):
                samples[start + offset] += 0.2 * math.sin(2 * math.pi * frequency * offset / rate)
        audio_metadata = {"synthesis": "sine wave", "sample_rate": rate}
    for name, noise in (("audio.wav", False), ("audio-noise.wav", True)):
        noise_rng = random.Random(seed + 999)
        values = [sample + (noise_rng.uniform(-0.01, 0.01) if noise else 0) for sample in samples]
        write_wave(directory / name, values, rate)
    write_performance(timed, rate, directory / "performance.mid")
    candidates = [frame for frame in range(rate, total - rate, rate // 20)
                  if all(not (start - rate // 100 <= frame <= end + rate // 100) for start, end, _ in timed)]
    if not candidates:
        raise ValueError("no safe silence found for audio crop")
    cut = min(candidates, key=lambda frame: abs(frame - total // 2))
    write_wave(directory / "audio-crop.wav", samples[:cut], rate)
    write_performance([event for event in timed if event[1] < cut], rate, directory / "performance-crop.mid")
    write_wave(directory / "audio-splice.wav", samples + samples, rate)
    write_performance(timed + [(start + total, end + total, pitch) for start, end, pitch in timed], rate,
                      directory / "performance-splice.mid")
    audio_metadata["crop_end_seconds"] = cut / rate
    audio_metadata["splice_offset_seconds"] = total / rate
    return audio_metadata


def generate_score(seed, directory, lilypond, pdftoppm):
    score = create(seed)
    events = score["events"]
    (directory / "reference.json").write_text(json.dumps(score, indent=2) + "\n")
    (directory / "score.ly").write_text(score_lilypond(score))
    ET.ElementTree(score_musicxml(score)).write(directory / "score.musicxml", encoding="utf-8", xml_declaration=True)
    xml = ET.parse(directory / "score.musicxml")
    xml_events = [(note.findtext("pitch/step"), note.findtext("pitch/octave"), int(note.findtext("duration")))
                  for note in xml.findall("./part/measure/note")]
    ordered = sorted(events, key=lambda e: (e["measure"], e["staff"], e["onset_ticks"]))
    expected_xml = [(e["step"], str(e["octave"]) if e["octave"] is not None else None, e["duration_ticks"]) for e in ordered]
    if xml_events != expected_xml:
        raise ValueError("MusicXML differs from event reference")
    env = {**os.environ, "SOURCE_DATE_EPOCH": "946684800", "TZ": "UTC"}
    subprocess.run([str(lilypond), "-dno-point-and-click", "-o", str(directory / "score"), str(directory / "score.ly")], check=True, capture_output=True, env=env)
    subprocess.run([str(pdftoppm), "-png", "-singlefile", "-r", "150", str(directory / "score.pdf"), str(directory / "page")], check=True, capture_output=True)
    midi = mido.MidiFile(directory / "score.midi")
    observed = []
    position = 0
    active = {}
    for message in mido.merge_tracks(midi.tracks):
        position += message.time
        key = (getattr(message, "channel", None), getattr(message, "note", None))
        if message.type == "note_on" and message.velocity:
            if key in active:
                raise ValueError("overlapping identical MIDI pitches")
            active[key] = position
        elif message.type in ("note_off", "note_on") and key in active:
            start = active.pop(key)
            observed.append((message.note, start / midi.ticks_per_beat, (position - start) / midi.ticks_per_beat))
    expected = sorted((e["pitch"], ((e["measure"] - 1) * score["beats"] * 4 + e["onset_ticks"]) / 4,
                       e["duration_ticks"] / 4) for e in events if not e["rest"])
    if sorted(observed) != expected or active:
        raise ValueError(f"LilyPond MIDI differs from reference: {observed!r} expected {expected!r}")
    image = Image.open(directory / "page.png")
    image.filter(ImageFilter.GaussianBlur(0.6)).save(directory / "blur.png")
    image.rotate(1.5, resample=Image.Resampling.BICUBIC, expand=True, fillcolor="white").save(directory / "rotate.png")
    gray = image.convert("L")
    bounds = ImageChops.invert(gray).point(lambda p: 255 if p > 20 else 0).getbbox()
    if not bounds:
        raise ValueError("rendered page is blank")
    left, top, right, bottom = bounds
    bounds = (max(0, left - 30), max(0, top - 30), min(image.width, right + 30), min(image.height, bottom + 30))
    image.crop(bounds).save(directory / "crop.png")
    score["crop_bounds"] = bounds
    return score


def private_path_allowed(path, repo):
    path = path.resolve()
    if not path.is_relative_to(repo):
        return True
    private = repo / "benchmarks/dataset/data/private"
    if os.name != "posix" or private.is_symlink() or not private.is_dir():
        return False
    info = private.stat()
    return info.st_uid == os.getuid() and not info.st_mode & 0o077 and path.is_relative_to(private)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--cases-dir", type=Path, help="Generated scenario directory")
    parser.add_argument("--lilypond", type=Path, required=True)
    parser.add_argument("--pdftoppm", type=Path, required=True)
    parser.add_argument("--seed", type=int)
    parser.add_argument("--count", type=int, default=5)
    parser.add_argument("--split", choices=("development", "test"), default="development")
    parser.add_argument("--audio-samples", type=Path, help="Ossia audio sample catalog directory")
    parser.add_argument("--ffmpeg", type=Path, help="FFmpeg executable for decoding sampled instruments")
    parser.add_argument("--instrument", choices=("piano", "guitar", "violin"), default="piano")
    args = parser.parse_args()
    if args.count < 1 or args.count > 100:
        parser.error("count must be between 1 and 100")
    if bool(args.audio_samples) != bool(args.ffmpeg):
        parser.error("--audio-samples and --ffmpeg must be supplied together")
    if args.instrument != "piano" and not args.audio_samples:
        parser.error("non-piano instruments require --audio-samples and --ffmpeg")
    if args.split == "test" and args.seed is None:
        parser.error("test split requires a private seed distinct from development")
    repo = Path(__file__).resolve().parents[2]
    if args.split == "test" and not private_path_allowed(args.output, repo):
        parser.error("test output must be outside the repository or inside the owner-restricted private directory")
    cases_dir = (args.cases_dir or (args.output / "cases" if args.split == "test" else
                 repo / "benchmarks/cases/generated" / args.output.name)).resolve()
    if args.split == "test" and not private_path_allowed(cases_dir, repo):
        parser.error("test scenarios must be outside the repository or inside the owner-restricted private directory")
    if cases_dir.exists():
        parser.error("scenario directory already exists")
    if args.seed is None:
        args.seed = 1211
    if args.split == "test":
        os.umask(0o077)
    args.output.mkdir(parents=True, exist_ok=False)
    root = args.output.resolve()
    lilypond = args.lilypond.resolve()
    pdftoppm = args.pdftoppm.resolve()
    source_root = Path(__file__).resolve().parent
    source_paths = [source_root / name for name in ("generate.py", "score.py", "sampler.py")]
    source_digests = [digest(path, source_root) for path in source_paths]
    cases = []
    for index in range(args.count):
        seed = args.seed + index
        case_id = f"original-{seed}"
        directory = root / case_id
        directory.mkdir()
        score = generate_score(seed, directory, lilypond, pdftoppm)
        audio = make_audio(score, directory, seed, args.audio_samples.resolve() if args.audio_samples else None,
                           args.ffmpeg.resolve() if args.ffmpeg else None, args.instrument)
        names = ("reference.json", "score.ly", "score.musicxml", "score.pdf", "score.midi", "page.png", "blur.png", "rotate.png", "crop.png",
                 "audio.wav", "audio-noise.wav", "performance.mid", "audio-crop.wav", "performance-crop.mid", "audio-splice.wav", "performance-splice.mid")
        cases.append({"id": case_id, "kind": "synthetic", "split": args.split,
                      "source_groups": [case_id], "seed": seed,
                      "files": {name: digest(directory / name, root) for name in names},
                      "reference_status": "automatically-cross-checked-midi; not visually verified",
                      "audio": {**audio, "reference": "performance.mid", "rendered_attack_latency": "isolated samples only; mixed waveform not independently aligned"},
                      "variants": {"blur.png": {"source": "page.png", "filter": "gaussian", "radius": 0.6},
                                   "rotate.png": {"source": "page.png", "degrees": 1.5, "expand": True},
                                   "crop.png": {"source": "page.png", "bounds": score["crop_bounds"], "scope": "all visible content"},
                                   "audio-noise.wav": {"source": "audio.wav", "noise": "uniform", "amplitude": 0.01, "seed": seed + 999},
                                   "audio-crop.wav": {"source": "audio.wav", "end_seconds": audio["crop_end_seconds"], "reference": "performance-crop.mid"},
                                   "audio-splice.wav": {"sources": ["audio.wav", "audio.wav"], "offset_seconds": audio["splice_offset_seconds"], "reference": "performance-splice.mid"}}})
    if source_digests != [digest(path, source_root) for path in source_paths]:
        raise RuntimeError("generator source changed during the run")
    document = {"version": 1, "generator": source_digests[0], "score_generator": source_digests[1], "sampler": source_digests[2],
                "environment": {"python": platform.python_version(), "pillow": pillow_version, "mido": mido.version_info.__str__()},
                "tools": {"lilypond": digest(lilypond, lilypond.parent), "pdftoppm": digest(pdftoppm, pdftoppm.parent)},
                "cases": cases}
    if args.ffmpeg:
        ffmpeg = args.ffmpeg.resolve()
        document["tools"]["ffmpeg"] = digest(ffmpeg, ffmpeg.parent)
    validate(document, root)
    (root / "manifest.json").write_text(json.dumps(document, indent=2) + "\n")
    cases_dir.mkdir(parents=True)
    midi_cases = [{"id": case["id"], "group": "score-generated", "split": case["split"],
                   "files": {"input": case["files"]["score.midi"], "reference_midi": case["files"]["score.midi"],
                             "reference_visual": case["files"]["score.pdf"]}} for case in cases]
    (cases_dir / "midi-corpus.json").write_text(json.dumps(midi_cases, indent=2) + "\n")
    performance_cases = [{**case, "group": "synthetic-performance",
                          "files": {**case["files"], "input": source["files"]["performance.mid"]}}
                         for case, source in zip(midi_cases, cases)]
    (cases_dir / "midi-performance-corpus.json").write_text(json.dumps(performance_cases, indent=2) + "\n")
    services = ("mobimml-piano", "muscriptor-small-fp32") if args.instrument == "piano" else ("muscriptor-small-fp32",)
    for service in services:
        audio_cases = [{"id": f'{case["id"]}-{variant}', "group": "synthetic-sampled" if args.audio_samples else "synthetic-sine", "split": case["split"],
                        "modelService": service, "midiNotation": {"engine": "ossia", "beatSource": "midi"},
                        "files": {"input": case["files"][variant], "performance_reference": case["files"][reference]}}
                       for case in cases for variant, reference in (("audio.wav", "performance.mid"), ("audio-noise.wav", "performance.mid"),
                                                                    ("audio-crop.wav", "performance-crop.mid"), ("audio-splice.wav", "performance-splice.mid"))]
        if service.startswith("muscriptor") and args.instrument != "piano":
            for audio_case in audio_cases:
                audio_case["audioOptions"] = {"instruments": ["acoustic_guitar" if args.instrument == "guitar" else "violin"]}
        (cases_dir / f"audio-{service}.json").write_text(json.dumps(audio_cases, indent=2) + "\n")
    catalog = {"version": 1, "files": [
        {**case["files"][name], "bytes": (root / case["files"][name]["path"]).stat().st_size}
        for case in cases for name in ("page.png", "blur.png", "rotate.png", "crop.png", "score.musicxml")]}
    catalog_path = root / "omr-catalog.json"
    catalog_path.write_text(json.dumps(catalog, indent=2) + "\n")
    for variant in ("page.png", "blur.png", "rotate.png", "crop.png"):
        omr_cases = {"version": 1, "dataset_manifest": os.path.relpath(catalog_path, cases_dir),
                     "dataset_manifest_sha256": digest(catalog_path, root)["sha256"],
                     "group": "synthetic-original", "cases": [
                         {"id": case["id"], "split": case["split"], "measure_numbers": ["1", "2", "3", "4"],
                          "files": {"jpg": case["files"][variant]["path"], "musicxml": case["files"]["score.musicxml"]["path"]}}
                         for case in cases]}
        (cases_dir / f"omr-{variant.removesuffix('.png')}.json").write_text(json.dumps(omr_cases, indent=2) + "\n")
    print(f"Generated {len(cases)} samples at {root}; scenarios at {cases_dir}")


if __name__ == "__main__":
    main()
