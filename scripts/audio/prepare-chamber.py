# /// script
# requires-python = ">=3.12"
# dependencies = ["imageio-ffmpeg==0.8.2", "numpy==2.5.3", "soundfile==0.14.0"]
# ///
"""Rebuild the chamber banks with uv run scripts/audio/prepare-chamber.py CACHE.

Requires curl and the workspace formatter. CACHE holds the source recordings.
"""

import argparse
import json
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import quote

import numpy as np
import soundfile as sf

from sample_files import RATE, fetch, write_sample

AUDIO = Path(__file__).resolve().parents[2] / "packages/ui/public/audio"
VSCO = "https://raw.githubusercontent.com/sgossner/VSCO-2-CE/440300901dfe9275fd84e0b7763af1f8443ae62e/"
IOWA = "https://theremin.music.uiowa.edu/"
NOTES = "C Db D Eb E F Gb G Ab A Bb B".split()
COMMON = {
    "source": "https://versilian-studios.com/vsco-community/",
    "license": "CC0-1.0",
    "licenseUrl": "https://creativecommons.org/publicdomain/zero/1.0/",
    "attribution": "Versilian Studios Chamber Orchestra 2 Community Edition",
}
BANKS = {
    "violin": {
        **COMMON,
        "name": "VSCO 2 CE Solo Violin",
        "processing": "Soft and forte bowed vibrato recordings.",
    },
    "flute": {
        **COMMON,
        "name": "VSCO 2 CE Flute",
        "processing": "Vibrato and straight sustained notes mapped to two velocity ranges.",
    },
    "cello": {
        "name": "University of Iowa Solo Cello",
        "source": IOWA + "MIS-Pitches-2012/MISCello2012.html",
        "license": "University of Iowa MIS",
        "licenseUrl": IOWA + "MIS.html",
        "attribution": "University of Iowa Electronic Music Studios, cello performed by Yoo-Jung Chang (2012).",
        "processing": "Bowed solo cello recordings from all four strings.",
    },
}


def pitch(key):
    return 12 * (int(key[-1]) + 1) + NOTES.index(key[:-1])


def recording(filename):
    if filename.startswith("LLVln_"):
        _, _, key, layer = Path(filename).stem.split("_")
        return (
            "violin",
            VSCO + "Strings/Solo%20Violin/Arco%20Vib/",
            pitch(key),
            (1, 84) if layer == "p" else (85, 127),
        )
    if filename.startswith("LDFlute_"):
        _, style, key, _, _ = filename.split("_")
        # VSCO flute labels middle C as C3, while the violin uses C4.
        return (
            "flute",
            VSCO + f"Woodwinds/Flute/{style}/",
            pitch(key) + 12,
            (1, 80) if style == "susvib" else (81, 127),
        )
    if filename.startswith("Cello."):
        folder = quote("sound files/MIS Pitches - 2014/Strings/Cello/")
        return "cello", IOWA + folder, pitch(filename.split(".")[-3]), (1, 127)
    raise ValueError(filename)


def tune(data, key):
    # Average several harmonics over the sustained tone. The lowest string
    # can have a stronger second or third harmonic than its fundamental.
    window = data[RATE // 3 : RATE * 2].mean(axis=1)
    size = 131072
    power = abs(np.fft.rfft(window * np.hanning(len(window)), size)) ** 2
    ratios = np.fft.rfftfreq(size, 1 / RATE) / (440 * 2 ** ((key - 69) / 12))
    weight = moment = 0
    for harmonic in range(1, 5):
        band = abs(ratios / harmonic - 1) < 0.04
        weight += power[band].sum()
        moment += (power[band] * ratios[band] / harmonic).sum()
    step = weight / moment
    if not 0.96 < step < 1.04:
        raise ValueError(f"Unreliable tuning at MIDI {key}")
    # Cubic interpolation keeps the small tuning correction smooth.
    pos = np.arange(1, len(data) - 2, step)
    i = pos.astype(int)
    t = (pos - i)[:, None]
    a, b, c, d = (data[i + j] for j in [-1, 0, 1, 2])
    return b + 0.5 * t * (
        c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a))
    )


def sustain(data, frames):
    if len(data) >= frames:
        return data[:frames].copy()
    # Look for a phase-aligned join before the recorded release. Both
    # channels share the same overlap so the stereo image stays stable.
    width = RATE // 6
    start = min(int(RATE * 0.65), len(data) // 3)
    end = len(data) - width
    if end <= start + RATE // 3:
        raise ValueError("No stable sustain region")
    mono = data.mean(axis=1)
    head = mono[start : start + width]
    search = end - RATE // 20
    windows = np.lib.stride_tricks.sliding_window_view(mono[search:], width)
    energy = np.einsum("ij,ij->i", windows, windows)
    offset = search + np.argmax((windows @ head) / np.sqrt(energy + 1e-12))
    fade = np.sin(np.linspace(0, np.pi / 2, width))[:, None] ** 2
    loop = data[start:offset].copy()
    loop[:width] = data[offset : offset + width] * (1 - fade) + loop[:width] * fade
    cycles = (frames - offset + len(loop) - 1) // len(loop)
    return np.concatenate([data[:offset]] + [loop] * cycles)[:frames]


def process(source, bank, key, low):
    data, rate = sf.read(source, always_2d=True)
    if rate != RATE or data.shape[1] != 2:
        raise ValueError(f"Unexpected format for {source}")
    block = RATE // 100
    envelope = np.mean(
        data[: len(data) // block * block].reshape(-1, block * 2) ** 2, axis=1
    )
    active = np.flatnonzero(envelope > np.percentile(envelope, 95) * 0.012)
    data = data[max(0, active[0] * block - RATE // 250) : active[-1] * block]
    data = tune(data, key)
    target = {"violin": -23, "flute": -24, "cello": -22}[bank]
    if low > 1:
        target += 1.5
    data = sustain(data, RATE * (15 if bank == "violin" else 12))
    rms = np.sqrt(np.mean(data[: RATE * 2] ** 2))
    data *= min(10 ** (target / 20) / rms, 0.68 / np.max(abs(data)))
    data[:100] *= np.linspace(0, 1, 100)[:, None]
    data[-RATE // 4 :] *= np.linspace(1, 0, RATE // 4)[:, None]
    return data


def prepare(cache, work):
    manifest = AUDIO / "manifest.json"
    catalog = json.loads(manifest.read_text())
    hashes = json.loads(Path(__file__).with_name("chamber-sources.json").read_text())
    samples = {bank: [] for bank in BANKS}
    for bank in BANKS:
        (work / bank).mkdir()
    for filename, digest in hashes.items():
        bank, folder, key, (low, high) = recording(filename)
        url = folder + filename
        source = fetch(cache / filename, url, digest)
        name = NOTES[key % 12] + str(key // 12 - 1) + ("-f" if low > 1 else "")
        write_sample(process(source, bank, key, low), work / bank / name)
        samples[bank].append(
            {
                "name": name,
                "pitch": key,
                "minVelocity": low,
                "maxVelocity": high,
                "ogg": f"{bank}/{name}.ogg",
                "mp3": f"{bank}/{name}.mp3",
                "sourceFile": url,
            }
        )
    for bank, info in BANKS.items():
        rows = sorted(samples[bank], key=lambda row: (row["pitch"], row["minVelocity"]))
        processing = (
            info["processing"]
            + " Trimmed, tuned, level-balanced, sustained with crossfades and encoded as 44.1 kHz Ogg Vorbis and MP3."
        )
        catalog["instruments"][bank] = {
            **info,
            "processing": processing,
            "notice": f"{bank}/LICENSE.txt",
            "range": [rows[0]["pitch"], rows[-1]["pitch"]],
            "samples": rows,
        }
        (work / bank / "LICENSE.txt").write_text(
            "\n".join(
                [
                    info["name"],
                    info["attribution"],
                    info["source"],
                    info["license"],
                    info["licenseUrl"],
                    processing,
                    "Individual recording URLs are listed in manifest.json.",
                ]
            )
            + "\n"
        )
        shutil.copytree(work / bank, AUDIO / bank, dirs_exist_ok=True)
    manifest.write_text(json.dumps(catalog, indent=2, ensure_ascii=False) + "\n")
    subprocess.run(
        ["pnpm", "exec", "vp", "fmt", str(manifest)], cwd=AUDIO.parents[3], check=True
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    cache = parser.parse_args().cache.resolve()
    if cache == AUDIO or AUDIO in cache.parents:
        parser.error("source recordings must stay outside the packaged audio directory")
    cache.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as temp:
        prepare(cache, Path(temp))
