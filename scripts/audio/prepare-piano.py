# /// script
# requires-python = ">=3.12"
# dependencies = ["imageio-ffmpeg==0.8.2", "numpy==2.5.3", "soundfile==0.14.0"]
# ///
"""Rebuild the two outer piano layers with uv run scripts/audio/prepare-piano.py CACHE.

The original center recordings stay in place. Without CACHE, recalibrate the
checked-in files. Pass --check for offline verification without writing.
"""

import argparse
import json
import shutil
import subprocess
import tarfile
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
import soundfile as sf

from sample_files import RATE, fetch, write_sample

AUDIO = Path(__file__).resolve().parents[2] / "packages/ui/public/audio"
URL = "https://freepats.zenvoid.org/Piano/SalamanderGrandPiano/SalamanderGrandPianoV3+20161209_44khz16bit.tar.xz"
SHA256 = "58750eb1366761e187f71ddb9b932355ea894d28ec4331e74ab8acb44c819936"
PREFIX = "SalamanderGrandPianoV3_44.1khz16bit/44.1khz16bit/"
ATTACK = RATE // 4
# Source take and range. Retain the original 30 center entries first.
LAYERS = [("", 8, 64, 95), ("soft", 3, 1, 63), ("loud", 15, 96, 127)]


def attack(path):
    # Measure the strike, without flattening the natural decay of high notes.
    data, rate = sf.read(path, frames=ATTACK, always_2d=True)
    power = np.mean(data**2)
    if rate != RATE or data.shape != (ATTACK, 2) or not np.isfinite(power) or power <= 0:
        raise ValueError(f"Invalid piano attack in {path}")
    return data


def power_db(data):
    return 10 * np.log10(np.mean(data**2))


def align(data, center):
    # Keep both microphones together. Search ±10 ms around the original
    # attack for the best stereo phase match, avoiding cancellation in blends.
    limit = RATE // 100
    padded = np.pad(data[: ATTACK + limit], ((limit, 0), (0, 0)))
    matches = sum(
        np.correlate(padded[:, side], center[:, side], mode="valid") for side in range(2)
    )
    shift = int(np.argmax(matches)) - limit
    data = np.pad(data[max(0, shift) :], ((max(0, -shift), 0), (0, 0)))
    if shift > 0:
        fade = RATE // 500
        data[:fade] *= np.linspace(0, 1, fade)[:, None]
    if len(data) > 10 * RATE:
        data = data[: 10 * RATE]
        data[-RATE:] *= np.linspace(1, 0, RATE)[:, None]
    # The renderer applies dynamics once, independently of timbre.
    return data * 10 ** ((power_db(center) - power_db(data[:ATTACK])) / 20)


def encode(cache, groups, work):
    cache.mkdir(parents=True, exist_ok=True)
    archive = fetch(cache / URL.split("/")[-1], URL, SHA256)
    targets = {
        PREFIX + sample["sourceFile"]: (sample, AUDIO / center["ogg"])
        for center, soft, loud in groups
        for sample in (soft, loud)
    }
    with tarfile.open(archive, mode="r|xz") as bundle:
        for member in bundle:
            if member.name not in targets:
                continue
            sample, center_path = targets.pop(member.name)
            with bundle.extractfile(member) as file:
                data, rate = sf.read(BytesIO(file.read()), always_2d=True)
            if rate != RATE or data.shape[1] != 2:
                raise ValueError(f"Invalid recording {member.name}")
            write_sample(
                align(data, attack(center_path)),
                work / sample["name"],
                ogg_quality=3,
                mp3_quality=5,
            )
    if targets:
        raise ValueError(f"Missing piano recordings: {list(targets)}")


def layers(pitch):
    root = ["C", "Ds", "Fs", "A"][pitch % 12 // 3] + str(pitch // 12 - 1)
    samples = []
    for label, source, low, high in LAYERS:
        name = f"{root}-{label}" if label else root
        samples.append(
            dict(
                name=name,
                pitch=pitch,
                ogg=f"salamander/{name}.ogg",
                mp3=f"salamander/{name}.mp3",
                minVelocity=low,
                maxVelocity=high,
                sourceFile=f"{root.replace('s', '#')}v{source}.wav",
            )
        )
    return samples


def calibrate(groups, work):
    db = np.array([power_db(attack(AUDIO / center["ogg"])) for center, _, _ in groups])
    # Smooth local steps without flattening the register curve.
    target = np.convolve(np.pad(db, 1, mode="edge"), [0.25, 0.5, 0.25], mode="valid")
    gains = np.round(10 ** (np.clip(target - db, -2, 2) / 20), 5)
    for group, gain in zip(groups, gains, strict=True):
        for sample in group:
            sample["gain"] = float(gain)

    # Both decoders share the Ogg calibration. Check the encoded waveforms
    # so that lossy compression cannot introduce a jump at a blend boundary.
    for codec in ("ogg", "mp3"):
        levels = []
        for center, soft, loud in groups:
            y = attack(AUDIO / center[codec])
            levels.append([power_db(y)])
            for layer, lower in [(soft, soft), (loud, center)]:
                x = attack(work / Path(layer[codec]).name)
                levels[-1].append(power_db(x))
                corr = np.sum(x * y) / np.sqrt(np.sum(x**2) * np.sum(y**2))
                if codec == "ogg":
                    lower["correlationToNext"] = round(float(corr), 5)
                if (
                    not 0 <= corr <= 1
                    or abs(corr - lower["correlationToNext"]) > 0.05
                    or abs(power_db(x) - power_db(y)) > 0.4
                ):
                    raise ValueError(f"Poor piano layer match for {layer[codec]}")
        for layer in np.array(levels).T:
            before = np.abs(np.diff(layer))
            after = np.abs(np.diff(layer + 20 * np.log10(gains)))
            if after.max() >= before.max() or np.median(after) >= np.median(before):
                raise ValueError(f"Piano calibration did not reduce {codec} level steps")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path, nargs="?")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    manifest = AUDIO / "manifest.json"
    catalog = json.loads(manifest.read_text(encoding="utf-8"))
    piano = catalog["instruments"]["piano"]
    groups = [layers(pitch) for pitch in range(21, 109, 3)]
    if args.cache:
        cache = args.cache.resolve()
        if args.check or cache == AUDIO or AUDIO in cache.parents:
            parser.error("Use a cache outside the audio folder and omit --check to rebuild")
        with TemporaryDirectory() as path:
            work = Path(path)
            encode(cache, groups, work)
            calibrate(groups, work)
            shutil.copytree(work, AUDIO / "salamander", dirs_exist_ok=True)
    else:
        calibrate(groups, AUDIO / "salamander")
    piano["samples"] = [sample for layer in zip(*groups, strict=True) for sample in layer]
    piano["name"] = "Salamander Grand Piano V2 & V3"
    piano["pianoVelocities"] = [48, 80, 112]
    piano["processing"] = (
        "Original center recordings with soft and loud strikes from Salamander V3 "
        "(20161209, 44.1 kHz). Outer layers aligned, level matched, limited to 10 s "
        "with a tail fade when shortened, and encoded as OGG and MP3. Playback "
        "gains smooth attack levels between neighboring keys by up to 2 dB per root."
    )
    if args.check:
        if catalog != json.loads(manifest.read_text(encoding="utf-8")):
            raise ValueError("Run uv run scripts/audio/prepare-piano.py to update the piano")
        return
    manifest.write_text(
        json.dumps(catalog, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    subprocess.run(
        ["pnpm", "exec", "vp", "fmt", str(manifest)], cwd=AUDIO.parents[3], check=True
    )


if __name__ == "__main__":
    main()
