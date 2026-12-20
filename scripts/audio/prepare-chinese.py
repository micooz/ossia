# /// script
# requires-python = ">=3.12"
# dependencies = ["imageio-ffmpeg==0.8.2", "numpy==2.5.3", "soundfile==0.14.0"]
# ///
"""Rebuild the Chinese traditional instrument banks with uv run scripts/audio/prepare-chinese.py CACHE.

Requires curl and the workspace formatter. CACHE holds the verified source recordings
(Zenodo ErhuPT archive and VCSL Dan Tranh recordings).
"""

import argparse
import json
import shutil
import subprocess
import zipfile
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import quote

import imageio_ffmpeg
import numpy as np

from sample_files import RATE, fetch, write_sample

AUDIO = Path(__file__).resolve().parents[2] / "packages/ui/public/audio"
ERHU_ARCHIVE = "https://zenodo.org/api/records/4320991/files/ErhuPT.zip/content"
VCSL = "https://raw.githubusercontent.com/sgossner/VCSL/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e/"
NOTES = "C Db D Eb E F Gb G Ab A Bb B".split()

BANKS = {
    "erhu": {
        "name": "ErhuPT Solo Erhu",
        "source": "https://doi.org/10.5281/zenodo.4320991",
        "license": "CC-BY-4.0",
        "licenseUrl": "https://creativecommons.org/licenses/by/4.0/",
        "attribution": "Erhu Playing Technique Dataset (ErhuPT) by Zehao Wang and Jingru Li (Peking University)",
        "processing": "Selected sustained detache recordings across D4-G6.",
    },
    "guzheng": {
        "name": "VCSL Dan Tranh (Guzheng)",
        "source": "https://github.com/sgossner/VCSL",
        "license": "CC0-1.0",
        "licenseUrl": "https://creativecommons.org/publicdomain/zero/1.0/",
        "attribution": "Versilian Community Sample Library (VCSL) Dan Tranh (re-tuned plucked zither samples)",
        "releaseMs": 1200,
    },
}
LEVELS = {"erhu": -23, "guzheng": -21}
GUZHENG_LAYERS = [
    (1, 54, -3, "-mf"),
    (55, 94, -1, "-f"),
    (95, 127, 1, "-ff"),
]


def load_stereo(source, highpass_hz=None):
    cmd = [
        imageio_ffmpeg.get_ffmpeg_exe(),
        "-loglevel",
        "error",
        "-i",
        str(source),
    ]
    if highpass_hz is not None:
        cmd.extend(["-af", f"highpass=f={highpass_hz:.2f}"])
    cmd.extend(["-f", "f32le", "-ar", str(RATE), "-ac", "2", "pipe:1"])
    raw = subprocess.check_output(cmd)
    return np.frombuffer(raw, dtype="<f4").reshape(-1, 2).copy()


def tune(data, key, plucked=False):
    start = int(RATE * 0.03) if plucked else min(RATE // 4, len(data) // 5)
    end = min(len(data), start + (RATE if plucked else RATE * 2))
    window = data[start:end].mean(axis=1)
    size = 131072
    power = abs(np.fft.rfft(window * np.hanning(len(window)), size)) ** 2
    ratios = np.fft.rfftfreq(size, 1 / RATE) / (440 * 2 ** ((key - 69) / 12))
    weight = moment = 0
    for harmonic in range(1, 7 if plucked else 5):
        band = abs(ratios / harmonic - 1) < 0.05
        weight += power[band].sum()
        moment += (power[band] * ratios[band] / harmonic).sum()
    step = weight / moment
    if not 0.95 < step < 1.05:
        raise ValueError(f"Unreliable tuning at MIDI {key}: step={step}")
    pos = np.arange(1, len(data) - 2, step)
    i = pos.astype(int)
    t = (pos - i)[:, None]
    a, b, c, d = (data[i + j] for j in [-1, 0, 1, 2])
    return b + 0.5 * t * (
        c - a + t * (2 * a - 5 * b + 4 * c - d + t * (3 * (b - c) + d - a))
    )


def main_stroke(data):
    block = RATE // 50
    power = np.mean(
        data[: len(data) // block * block].reshape(-1, block * 2) ** 2, axis=1
    )
    peak = float(np.percentile(power, 95))
    # Locate the longest contiguous sustained region above 10% power (~31% RMS).
    above = power > peak * 0.10
    best_s = best_e = 0
    cur_s = None
    for i, ok in enumerate(above):
        if ok and cur_s is None:
            cur_s = i
        elif not ok and cur_s is not None:
            if i - cur_s > best_e - best_s:
                best_s, best_e = cur_s, i
            cur_s = None
    if cur_s is not None and len(above) - cur_s > best_e - best_s:
        best_s, best_e = cur_s, len(above)
    # Include the natural bow attack right before the sustained body.
    attack = best_s
    while attack > 0 and power[attack - 1] > peak * 0.005:
        attack -= 1
    return data[max(0, attack * block - RATE // 250) : best_e * block]


def before_release(data):
    block = RATE // 10
    power = np.mean(
        data[: len(data) // block * block].reshape(-1, block * 2) ** 2, axis=1
    )
    if len(power) < 6:
        return data
    body = np.median(power[len(power) // 4 : len(power) // 2])
    for i in range(len(power) // 2, len(power)):
        if power[i] < body / 2 or power[i] > body * 2:
            return data[: i * block]
    return data


def sustain(data, frames):
    if len(data) >= frames:
        return data[:frames].copy()
    width = min(RATE // 6, len(data) // 5)
    start = min(int(RATE * 0.35), len(data) // 4)
    end = len(data) - width
    if end <= start + width:
        raise ValueError("No stable sustain region")
    mono = data.mean(axis=1)
    head = mono[start : start + width]
    search = max(start + width, end - RATE // 20)
    windows = np.lib.stride_tricks.sliding_window_view(mono[search:], width)
    energy = np.einsum("ij,ij->i", windows, windows)
    offset = search + int(np.argmax((windows @ head) / np.sqrt(energy + 1e-12)))
    fade = np.sin(np.linspace(0, np.pi / 2, width))[:, None] ** 2
    loop = data[start:offset].copy()
    loop[:width] = data[offset : offset + width] * (1 - fade) + loop[:width] * fade
    cycles = (frames - offset + len(loop) - 1) // len(loop)
    return np.concatenate([data[:offset]] + [loop] * cycles)[:frames]


def process(source, bank, key, target):
    tone = 440 * 2 ** ((key - 69) / 12)
    data = load_stereo(source, highpass_hz=min(120, tone * 0.5))
    block = RATE // 100
    envelope = np.mean(
        data[: len(data) // block * block].reshape(-1, block * 2) ** 2, axis=1
    )
    if bank == "guzheng":
        active = np.flatnonzero(envelope > envelope.max() * 1e-5)
        data = data[max(0, active[0] * block - RATE // 250) : (active[-1] + 1) * block]
        data = tune(data, key, plucked=True)
        data = tune(data, key, plucked=True)[: 12 * RATE]
        gain_window = min(len(data), RATE // 4)
        peak_ceiling = 0.78
    else:
        data = main_stroke(data)
        data = tune(data, key)
        trimmed = before_release(data)
        if len(trimmed) > int(RATE * 0.85):
            data = trimmed
        data = sustain(data, RATE * 10)
        gain_window = RATE * 2
        peak_ceiling = 0.60
    rms = np.sqrt(np.mean(data[:gain_window] ** 2))
    data *= min(10 ** (target / 20) / rms, peak_ceiling / np.max(abs(data)))
    data[:100] *= np.linspace(0, 1, 100)[:, None]
    fade = min(len(data) // 4, RATE // 4)
    data[-fade:] *= np.linspace(1, 0, fade)[:, None]
    return data


def prepare(cache, work):
    sources = json.loads(Path(__file__).with_name("chinese-sources.json").read_text())
    manifest = AUDIO / "manifest.json"
    catalog = json.loads(manifest.read_text())
    samples = {bank: [] for bank in BANKS}
    for bank in BANKS:
        (work / bank).mkdir()

    # Erhu from pinned Zenodo ErhuPT archive.
    erhu_spec = sources["erhu"]
    archive_info = erhu_spec["archive"]
    archive_path = fetch(
        cache / archive_info["file"], ERHU_ARCHIVE, archive_info["sha256"]
    )
    erhu_tmp = work / "erhu-src"
    erhu_tmp.mkdir()
    with zipfile.ZipFile(archive_path) as zf:
        for key_str, member in sorted(erhu_spec["notes"].items(), key=lambda x: int(x[0])):
            key = int(key_str)
            extracted = Path(zf.extract(member, erhu_tmp))
            name = NOTES[key % 12] + str(key // 12 - 1)
            write_sample(process(extracted, "erhu", key, LEVELS["erhu"]), work / "erhu" / name)
            samples["erhu"].append(
                {
                    "name": name,
                    "pitch": key,
                    "minVelocity": 1,
                    "maxVelocity": 127,
                    "ogg": f"erhu/{name}.ogg",
                    "mp3": f"erhu/{name}.mp3",
                    "sourceFile": f"{ERHU_ARCHIVE}#{member}",
                }
            )

    # Guzheng from pinned VCSL Dan Tranh recordings (3 velocity layers).
    for key_str, layers in sorted(sources["guzheng"].items(), key=lambda x: int(x[0])):
        key = int(key_str)
        for take_map, (low, high, delta, suffix) in zip(layers, GUZHENG_LAYERS, strict=True):
            [(rel, digest)] = list(take_map.items())
            url = VCSL + quote(rel)
            source = fetch(cache / Path(rel).name, url, digest)
            name = NOTES[key % 12] + str(key // 12 - 1) + suffix
            write_sample(
                process(source, "guzheng", key, LEVELS["guzheng"] + delta),
                work / "guzheng" / name,
            )
            samples["guzheng"].append(
                {
                    "name": name,
                    "pitch": key,
                    "minVelocity": low,
                    "maxVelocity": high,
                    "ogg": f"guzheng/{name}.ogg",
                    "mp3": f"guzheng/{name}.mp3",
                    "sourceFile": url,
                }
            )

    for bank, info in BANKS.items():
        rows = sorted(samples[bank], key=lambda row: (row["pitch"], row["minVelocity"]))
        if bank == "guzheng":
            processing = (
                "Re-tuned 3-velocity-layer plucked zither recordings across B2-B5 with natural decay. "
                "Trimmed, tuned, level-balanced and encoded as 44.1 kHz Ogg Vorbis and MP3."
            )
        else:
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
        shutil.rmtree(AUDIO / bank, ignore_errors=True)
        shutil.copytree(work / bank, AUDIO / bank)
    manifest.write_text(json.dumps(catalog, indent=2, ensure_ascii=False) + "\n")
    subprocess.run(
        ["pnpm", "exec", "vp", "fmt", str(manifest)], cwd=AUDIO.parents[3], check=True
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    args = parser.parse_args()
    cache = args.cache.resolve()
    if cache == AUDIO or AUDIO in cache.parents:
        parser.error("source recordings must stay outside the packaged audio directory")
    cache.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as temp:
        prepare(cache, Path(temp))
