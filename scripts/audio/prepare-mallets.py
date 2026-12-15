# /// script
# requires-python = ">=3.12"
# dependencies = ["imageio-ffmpeg==0.8.2", "numpy==2.5.3", "soundfile==0.14.0"]
# ///
"""Rebuild pitched percussion and celesta with uv run scripts/audio/prepare-mallets.py CACHE.

The cache holds the original VCSL hits and the pinned stereo celesta SoundFont.
Requires curl and the workspace formatter.
"""

import argparse
import json
import shutil
import struct
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.parse import quote

import imageio_ffmpeg
import numpy as np
import soundfile as sf

from sample_files import RATE, fetch, write_sample

AUDIO = Path(__file__).resolve().parents[2] / "packages/ui/public/audio"
VCSL = "https://raw.githubusercontent.com/sgossner/VCSL/c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e/"
CELESTA = (
    "https://gitlab.com/api/v4/projects/echoparallax%2Fa-sampled-celesta/repository/files/"
    "Samples%2FCelesta%20Tuned%20Denoised%20Mix.sf2/raw?ref=934c7fd6ab414668dcb7acf391745337bc6c426a&lfs=true"
)
CELESTA_SHA = "7b1fd51545e232b215895690118a9a88a3615ef5ed65f48d3fe41b5d72febf53"
# Bank name, release time in milliseconds and attack RMS in dBFS.
BANKS = {
    "celesta": ("A Sampled Celesta", 650, -23),
    "timpani": ("VCSL Timpani", 850, -19),
    "glockenspiel": ("VCSL Glockenspiel", 1200, -27),
    "xylophone": ("VCSL Xylophone", 450, -23),
    "marimba": ("VCSL Marimba", 800, -21),
    "vibraphone": ("VCSL Vibraphone", 700, -24),
    "tubularbells": ("VCSL Tubular Bells", 1300, -24),
}
LAYERS = {
    1: [(1, 127, 0)],
    2: [(1, 83, -3), (84, 127, 0)],
    3: [(1, 54, -6), (55, 94, -3), (95, 127, 0)],
}


def celesta_notes(cache):
    # Extract only played keys from this verified bank, excluding the
    # release, pedal and mechanism noise samples assigned below C4.
    raw = fetch(cache / "celesta.sf2", CELESTA, CELESTA_SHA).read_bytes()
    header = struct.Struct("<20sIIIIIBbHH")
    offset = raw.rindex(b"shdr")
    size = struct.unpack_from("<I", raw, offset + 4)[0]
    headers = list(header.iter_unpack(raw[offset + 8 : offset + 8 + size]))
    pcm = np.frombuffer(raw, "<i2", offset=raw.index(b"smpl") + 8)
    for i, (name, start, end, _, _, rate, key, _, link, channel) in enumerate(headers):
        if channel != 4 or key < 60 or key % 2:
            continue
        _, other, stop, _, _, hz, pitch, _, back, side = headers[link]
        if (hz, pitch, back, side, stop - other) != (rate, key, i, 2, end - start):
            raise ValueError(f"Invalid stereo link for {name!r}")
        data = np.column_stack([pcm[start:end], pcm[other:stop]]) / 32768
        yield key, 1, 127, 0, 1, CELESTA + f"#midi-{key}", data, rate


def vcsl_notes(cache, roots):
    for pitch, layers in roots.items():
        for takes, (low, high, delta) in zip(layers, LAYERS[len(layers)], strict=True):
            for i, (path, digest) in enumerate(sorted(takes.items()), 1):
                url = VCSL + quote(path)
                data, rate = sf.read(
                    fetch(cache / Path(path).name, url, digest), always_2d=True
                )
                yield int(pitch), low, high, delta, i, url, data, rate


def process(data, rate, bank, pitch, level, source_pitch):
    if data.shape[1] != 2 or rate not in (44100, 48000):
        raise ValueError("Expected a stereo recording at 44.1 or 48 kHz")
    # Keep the transient, discard pre-roll and preserve the original decay.
    peak = np.max(abs(data))
    attack = np.argmax(np.max(abs(data), axis=1) > peak * 0.05)
    data = data[max(0, attack - rate // 250) : attack + 10 * rate]
    # Bells have inharmonic partials. Locate only the expected strike tone,
    # not the loudest peak. The tubular bell mode is an octave above the key.
    tone = 440 * 2 ** ((pitch - 69) / 12)
    if bank == "tubularbells":
        tone *= 2
    window = data[:rate].mean(axis=1)
    bins = 262144
    spectrum = abs(np.fft.rfft(window * np.hanning(len(window)), bins))
    freq = np.fft.rfftfreq(bins, 1 / rate)
    expected = tone * 2 ** ((source_pitch - pitch) / 12)
    band = np.flatnonzero(abs(freq / expected - 1) < 0.045)
    found = freq[band[np.argmax(spectrum[band])]]
    if abs(found / expected - 1) > 0.04:
        raise ValueError(f"Unexpected strike tone at {bank} {pitch}: {found}")
    # Resample once for tuning and output rate. Remove low-frequency
    # room rumble well below the pitched note, especially on quiet hits.
    pcm = subprocess.check_output(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-loglevel",
            "error",
            "-f",
            "f32le",
            "-ar",
            str(round(rate * tone / found)),
            "-ac",
            "2",
            "-i",
            "pipe:0",
            "-af",
            f"highpass=f={min(120, tone / 4):.2f}",
            "-ar",
            str(RATE),
            "-f",
            "f32le",
            "pipe:1",
        ],
        input=data.astype("<f4").tobytes(),
    )
    data = np.frombuffer(pcm, "<f4").reshape(-1, 2).copy()
    rms = np.sqrt(np.mean(data[: RATE // 6] ** 2))
    data *= min(10 ** (level / 20) / rms, 0.72 / np.max(abs(data)))
    fade = min(len(data) // 5, RATE // 5)
    data[-fade:] *= np.linspace(1, 0, fade)[:, None]
    return data


def prepare(cache, work):
    manifest = AUDIO / "manifest.json"
    catalog = json.loads(manifest.read_text())
    sources = json.loads(Path(__file__).with_name("mallet-sources.json").read_text())
    for bank, (title, release, level) in BANKS.items():
        directory = work / bank
        directory.mkdir()
        celesta = bank == "celesta"
        notes = celesta_notes(cache) if celesta else vcsl_notes(cache, sources[bank])
        samples = []
        for key, low, high, delta, take, url, data, rate in notes:
            name = f"{key}-v{low}-{take}"
            # Only the loud take for G6 was recorded on the adjacent G sharp.
            source_pitch = 104 if url.endswith("glock_loud_G%236_01.wav") else key
            write_sample(
                process(data, rate, bank, key, level + delta, source_pitch),
                directory / name,
            )
            samples.append(
                dict(
                    name=name,
                    pitch=key,
                    minVelocity=low,
                    maxVelocity=high,
                    ogg=f"{bank}/{name}.ogg",
                    mp3=f"{bank}/{name}.mp3",
                    sourceFile=url,
                )
            )
        samples.sort(key=lambda s: (s["pitch"], s["minVelocity"], s["name"]))
        source = (
            "https://gitlab.com/echoparallax/a-sampled-celesta"
            if celesta
            else "https://github.com/sgossner/VCSL"
        )
        credit = (
            "Neil Bickford"
            if celesta
            else "Versilian Studios, Versilian Community Sample Library"
        )
        processing = "Selected stereo strikes, trimmed, tuned and level-balanced with natural decay. Encoded as 44.1 kHz Ogg Vorbis and MP3."
        license_url = "https://creativecommons.org/publicdomain/zero/1.0/"
        (directory / "LICENSE.txt").write_text(
            "\n".join([title, credit, source, "CC0-1.0", license_url, processing])
            + "\n"
        )
        catalog["instruments"][bank] = dict(
            name=title,
            source=source,
            attribution=credit,
            notice=f"{bank}/LICENSE.txt",
            license="CC0-1.0",
            licenseUrl=license_url,
            processing=processing,
            range=[samples[0]["pitch"], samples[-1]["pitch"]],
            releaseMs=release,
            samples=samples,
        )
    for bank in BANKS:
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
