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
from urllib.parse import quote, unquote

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


# The target level is the RMS before velocity and master gain. The harp
# uses the attack window instead of the sustained portion of the note.
ORCHESTRA = {
    "viola": ("Viola Section", -23),
    "contrabass": ("Solo Contrabass", -22),
    "harp": ("Harp", -21),
    "strings": ("String Ensemble", -24),
    "piccolo": ("Piccolo", -26),
    "oboe": ("Oboe", -24),
    "clarinet": ("Clarinet", -23),
    "bassoon": ("Bassoon", -23),
    "horn": ("French Horn", -23),
    "trumpet": ("Trumpet", -25),
    "trombone": ("Tenor Trombone", -24),
    "tuba": ("Tuba", -23),
}


def orchestra_recordings():
    # Use the exact archive path and digest for each take. Pitch is the
    # sounding MIDI key, independent of the written transposition. VSCO
    # v1 precedes v2/v3/v4 regardless of JSON property order.
    sources = json.loads(Path(__file__).with_name("orchestra-sources.json").read_text())
    for bank, roots in sources.items():
        for key, takes in roots.items():
            layers = [(1, 127)] if len(takes) == 1 else [(1, 84), (85, 127)]
            for (path, digest), velocity in zip(
                sorted(takes.items()), layers, strict=True
            ):
                yield bank, VSCO + quote(path), int(key), velocity, digest


def chamber_recordings():
    hashes = json.loads(Path(__file__).with_name("chamber-sources.json").read_text())
    for filename, digest in hashes.items():
        bank, folder, key, velocity = recording(filename)
        yield bank, folder + filename, key, velocity, digest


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


def tune(data, key, plucked=False):
    # Average several harmonics over the sustained tone. The lowest string
    # can have a stronger second or third harmonic than its fundamental.
    window = data[0 if plucked else RATE // 3 : RATE * 2].mean(axis=1)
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


def before_release(data):
    # The Iowa takes include a change in bow pressure and room decay.
    # Stop at the first departure from the body of the note, before
    # correlating waveforms. Phase alone cannot distinguish a quiet tail.
    block = RATE // 10
    power = np.mean(
        data[: len(data) // block * block].reshape(-1, block * 2) ** 2, axis=1
    )
    body = np.median(power[len(power) // 4 : len(power) // 2])
    for i in range(len(power) // 2, len(power)):
        if power[i] < body / 2 or power[i] > body * 2:
            return data[: i * block]
    return data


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


def process(source, bank, key, low, target):
    data, rate = sf.read(source, always_2d=True)
    if rate != RATE or data.shape[1] != 2:
        raise ValueError(f"Unexpected format for {source}")
    block = RATE // 100
    envelope = np.mean(
        data[: len(data) // block * block].reshape(-1, block * 2) ** 2, axis=1
    )
    if bank == "harp":
        # A pluck decays naturally. Retain quiet resonance and never loop it.
        active = np.flatnonzero(envelope > envelope.max() * 1e-5)
        data = data[max(0, active[0] * block - RATE // 250) : (active[-1] + 1) * block]
        data = tune(data, key, plucked=True)[: 12 * RATE]
        gain_window = RATE // 4
    else:
        active = np.flatnonzero(envelope > np.percentile(envelope, 95) * 0.012)
        data = data[max(0, active[0] * block - RATE // 250) : active[-1] * block]
        data = tune(data, key)
        if bank == "cello":
            data = before_release(data)
        length = 10 if bank in ORCHESTRA else (15 if bank == "violin" else 12)
        data = sustain(data, RATE * length)
        gain_window = RATE * 2
    if low > 1:
        target += 1.5
    rms = np.sqrt(np.mean(data[:gain_window] ** 2))
    data *= min(10 ** (target / 20) / rms, 0.68 / np.max(abs(data)))
    data[:100] *= np.linspace(0, 1, 100)[:, None]
    fade = min(len(data) // 4, RATE // 4)
    data[-fade:] *= np.linspace(1, 0, fade)[:, None]
    return data


def prepare(cache, work, orchestra):
    manifest = AUDIO / "manifest.json"
    catalog = json.loads(manifest.read_text())
    if orchestra:
        banks = {
            key: {**COMMON, "name": "VSCO 2 CE " + name}
            for key, (name, _) in ORCHESTRA.items()
        }
        banks["harp"]["releaseMs"] = 1200
        levels = {key: level for key, (_, level) in ORCHESTRA.items()}
        recordings = orchestra_recordings()
    else:
        banks = BANKS
        levels = {"violin": -23, "flute": -24, "cello": -22}
        recordings = chamber_recordings()
    samples = {bank: [] for bank in banks}
    for bank in banks:
        (work / bank).mkdir()
    for bank, url, key, (low, high), digest in recordings:
        source = fetch(cache / unquote(url.rsplit("/", 1)[1]), url, digest)
        name = NOTES[key % 12] + str(key // 12 - 1) + ("-f" if low > 1 else "")
        write_sample(process(source, bank, key, low, levels[bank]), work / bank / name)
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
    for bank, info in banks.items():
        rows = sorted(samples[bank], key=lambda row: (row["pitch"], row["minVelocity"]))
        if bank == "harp":
            processing = "Plucked notes with natural decay. Trimmed, tuned, level-balanced and encoded as 44.1 kHz Ogg Vorbis and MP3."
        else:
            description = info.get("processing", "Sustained orchestral recordings.")
            if bank == "strings":
                description = "Cello, viola and violin sections assigned by register."
            processing = (
                description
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
    parser.add_argument(
        "--orchestra", action="store_true", help="build the additional orchestral banks"
    )
    args = parser.parse_args()
    cache = args.cache.resolve()
    if cache == AUDIO or AUDIO in cache.parents:
        parser.error("source recordings must stay outside the packaged audio directory")
    cache.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as temp:
        prepare(cache, Path(temp), args.orchestra)
