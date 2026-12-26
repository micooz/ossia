# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.3", "soundfile==0.14.0"]
# ///
"""Calibrate the bundled piano with uv run scripts/audio/prepare-piano.py [--check].

Use the checked-in recordings directly. The same linear gain applies to both
encodings and is independent of key velocity and overall instrument volume.
"""

import argparse
import json
import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf

AUDIO = Path(__file__).resolve().parents[2] / "packages/ui/public/audio"


def attack_db(path):
    # A short stereo RMS window captures the strike without normalizing away
    # the faster natural decay of high notes.
    with sf.SoundFile(path) as source:
        frames = source.samplerate // 4
        attack = source.read(frames, always_2d=True)
    power = np.mean(attack**2)
    if len(attack) != frames or not np.isfinite(power) or power <= 0:
        raise ValueError(f"Invalid piano attack in {path}")
    return 10 * np.log10(power)


def calibrate(samples):
    roots = sorted(samples, key=lambda sample: sample["pitch"])
    if len(roots) < 2 or np.any(np.diff([s["pitch"] for s in roots]) != 3):
        raise ValueError("Expected one piano sample per minor third")
    db = np.array([attack_db(AUDIO / s["ogg"]) for s in roots])
    # Smooth local steps while retaining the shape of the keyboard's register
    # curve. Replicate the endpoints and limit each correction to ±2 dB.
    target = np.convolve(np.pad(db, 1, mode="edge"), [0.25, 0.5, 0.25], mode="valid")
    gains = np.round(10 ** (np.clip(target - db, -2, 2) / 20), 5)
    for codec in ("ogg", "mp3"):
        levels = db
        if codec == "mp3":
            levels = np.array([attack_db(AUDIO / s["mp3"]) for s in roots])
        before = np.abs(np.diff(levels))
        after = np.abs(np.diff(levels + 20 * np.log10(gains)))
        if after.max() >= before.max() or np.median(after) >= np.median(before):
            raise ValueError(f"Piano calibration did not reduce {codec} level steps")
    for sample, gain in zip(roots, gains, strict=True):
        sample["gain"] = float(gain)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    manifest = AUDIO / "manifest.json"
    catalog = json.loads(manifest.read_text(encoding="utf-8"))
    piano = catalog["instruments"]["piano"]
    calibrate(piano["samples"])
    piano["processing"] = (
        "Selected piano notes in OGG and MP3 formats. Per-sample playback gains "
        "smooth attack levels between adjacent roots by up to 2 dB per recording."
    )
    if args.check:
        if catalog != json.loads(manifest.read_text(encoding="utf-8")):
            raise ValueError("Run uv run scripts/audio/prepare-piano.py to update piano gains")
        return
    manifest.write_text(
        json.dumps(catalog, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    subprocess.run(
        ["pnpm", "exec", "vp", "fmt", str(manifest)], cwd=AUDIO.parents[3], check=True
    )


if __name__ == "__main__":
    main()
