# /// script
# requires-python = ">=3.12"
# dependencies = ["imageio-ffmpeg==0.8.2", "numpy==2.5.3", "soundfile==0.14.0"]
# ///
"""Rebuild Ossia's acoustic drum bank with uv run scripts/audio/prepare-drums.py CACHE.

Requires curl, bsdtar, pnpm and the workspace dependencies. CACHE holds downloaded
sources. The bundled bank works offline without the preparation toolchain.
"""

import argparse
import hashlib
import json
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

import imageio_ffmpeg
import numpy as np
import soundfile as sf

AUDIO = Path(__file__).resolve().parents[2] / "packages/ui/public/audio"
RATE = 44100
MULDJORD = "MuldjordKit SFZ+FLAC-20201018"
PEARL = "BLACK_PEARL_2023_repack"
SOURCES = [
    {
        "name": "MuldjordKit FreePats 2020-10-18",
        "author": "Lars Muldjord, stereo edition by roberto@zenvoid.org for FreePats",
        "source": "https://freepats.zenvoid.org/Percussion/acoustic-drum-kit.html#MuldjordKit",
        "archive": "https://github.com/freepats/muldjordkit/releases/download/2020-10-18/MuldjordKit-SFZ%2BFLAC-20201018.7z",
        "sha256": "89261006296a9a4d93dfda2c1c5a3925215e24329f408c2c8bc1bcf6ea123c8f",
        "license": "CC-BY-4.0",
        "licenseUrl": "https://creativecommons.org/licenses/by/4.0/",
        "notice": "drums/CC-BY-4.0.txt",
    },
    {
        "name": "AVL Drumkits Black Pearl 2023 repack",
        "author": "Glen MacArthur (2015)",
        "source": "https://www.bandshed.net/avldrumkits/",
        "archive": "https://www.bandshed.net/sounds/AVLDrumkits_SFZ/BLACK_PEARL_2023_repack.zip",
        "sha256": "1ab43270ce4ea5d8794e98b158210a566e431d7e76646ef778ebabafba807609",
        "license": "CC-BY-SA-3.0",
        "licenseUrl": "https://creativecommons.org/licenses/by-sa/3.0/",
        "notice": "drums/AVL-Drumkits-License.pdf",
    },
]

# GM key, name, archive folder or Black Pearl filename stem, loud hit RMS (dBFS),
# then soft / medium / strong takes in playback order. Use different physical
# drums for the six toms, ordered by measured fundamental rather than SFZ key.
KIT = [
    (35, "acoustic-kick", "KdrumL", -18, [(4, 5), (12, 13), (22, 25)]),
    (36, "kick", "KdrumR", -18, [(2, 3), (9, 11), (20, 24)]),
    (37, "side-stick", "37-Pearl-14-SideStick", -24, [(1,), (3,), (5,)]),
    (38, "snare", "Snare1", -19, [(9, 11, 13), (29, 32, 34), (49, 53, 54)]),
    (40, "snare-edge", "40-Pearl-14-SnareEdge", -20, [(2,), (3,), (5,)]),
    (41, "low-floor-tom", "Tom4", -19, [(2,), (7,), (13,)]),
    (42, "closed-hat", "HihatClosed", -28, [(12, 14, 15), (20, 21, 22), (27, 29, 28)]),
    (43, "high-floor-tom", "41-Pearl-16-FloorTom", -19, [(2,), (3,), (5,)]),
    (44, "pedal-hat", "44-Sabian-13-HatPedal", -29, [(1,), (3,), (5,)]),
    (45, "low-tom", "Tom3", -19, [(2,), (5,), (14,)]),
    (46, "open-hat", "HihatOpen", -26, [(6, 7), (13, 15), (29, 30)]),
    (47, "low-mid-tom", "Tom2", -19, [(2,), (6,), (12,)]),
    (48, "high-mid-tom", "45-Pearl-12-Tom", -19, [(1,), (3,), (5,)]),
    (49, "crash-1", "CrashL", -24, [(4,), (6,), (9,)]),
    (50, "high-tom", "Tom1", -19, [(2,), (5,), (10,)]),
    (51, "ride-1", "RideR", -26, [(3,), (6,), (9,)]),
    (52, "china", "China", -24, [(3,), (6,), (11,)]),
    (53, "ride-bell", "RideRBell", -24, [(3,), (5,), (8,)]),
    (55, "splash", "55-Zildjian-10-Splash", -24, [(1,), (3,), (5,)]),
    (56, "cowbell", "56-Cowbell", -25, [(1,), (3,), (5,)]),
    (57, "crash-2", "CrashR", -24, [(3,), (6,), (11,)]),
    (59, "ride-2", "RideL", -26, [(3,), (6,), (10,)]),
]
LAYERS = [(1, 53, -8), (54, 95, -3.5), (96, 127, 0)]


def fetch(path, url, sha256):
    if not path.exists():
        subprocess.run(["curl", "-fLsS", "--retry", "2", "-o", path, url], check=True)
    with path.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != sha256:
            raise ValueError(f"Source checksum mismatch for {path}")
    return path


def encode(source, destination, level):
    data, rate = sf.read(source, always_2d=True)
    if rate != RATE or data.shape[1] not in (1, 2):
        raise ValueError(f"Unexpected source format for {source}")
    # Keep 1 ms of pre-attack. Match the first 100 ms so long cymbal tails
    # do not dominate level matching, and reserve headroom for simultaneous hits.
    peak = np.max(np.abs(data))
    onset = np.argmax(np.max(np.abs(data), axis=1) > peak * 0.05)
    data = data[max(0, onset - RATE // 1000) : 10 * RATE]
    rms = np.sqrt(np.mean(data[: RATE // 10] ** 2))
    data *= min(10 ** (level / 20) / rms, 0.63 / peak)
    fade = min(len(data) // 10, RATE)
    data[-fade:] *= np.cos(np.linspace(0, np.pi / 2, fade))[:, None] ** 2

    # Use one PCM input for both codecs and fixed Ogg serials on repeated runs.
    subprocess.run(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-loglevel",
            "error",
            "-f",
            "f32le",
            "-ar",
            str(RATE),
            "-ac",
            str(data.shape[1]),
            "-i",
            "pipe:0",
            "-bitexact",
            "-c:a",
            "libvorbis",
            "-q:a",
            "8",
            destination.with_suffix(".ogg"),
            "-bitexact",
            "-c:a",
            "libmp3lame",
            "-q:a",
            "0",
            destination.with_suffix(".mp3"),
        ],
        input=data.astype("<f4").tobytes(),
        check=True,
    )
    for suffix in (".ogg", ".mp3"):
        path = destination.with_suffix(suffix)
        decoded, rate = sf.read(path, always_2d=True)
        # MP3 decoders can retain a partial frame of trailing padding.
        padding = 1152 if suffix == ".mp3" else 0
        if (
            rate != RATE
            or decoded.shape[1] != data.shape[1]
            or not 0 <= len(decoded) - len(data) <= padding
            or not np.isfinite(decoded).all()
            or not 0.01 < np.max(np.abs(decoded)) < 1
        ):
            raise ValueError(
                f"Invalid encoded sample {path} {decoded.shape} vs {data.shape} peak {np.max(np.abs(decoded))}"
            )


def prepare(cache, work):
    for archive, source in zip(["drum.7z", "black.zip"], SOURCES, strict=True):
        path = fetch(cache / archive, source["archive"], source["sha256"])
        subprocess.run(["bsdtar", "-xf", path, "-C", work], check=True)
    notice = fetch(
        cache / "avl-license.pdf",
        "https://bandshed.net/pdf/AVL-Drumkits%20CC-BY-SA%20License.pdf",
        "baa7654dd723d79eb41fb548c3613a2674f01f4c4797784b017375db4d6f1f8c",
    )
    bank = work / "drums"
    bank.mkdir()
    license_text = (work / MULDJORD / "LICENSE.txt").read_bytes()
    (work / SOURCES[0]["notice"]).write_bytes(license_text.rstrip() + b"\n")
    shutil.copyfile(notice, work / SOURCES[1]["notice"])
    samples = []
    for pitch, drum, piece, level, takes in KIT:
        for (low, high, delta), group in zip(LAYERS, takes, strict=True):
            for index, take in enumerate(group, start=1):
                if piece[0].isdigit():
                    source = Path(PEARL) / f"{piece}-{take}.wav"
                else:
                    stem = "Snare" if piece == "Snare1" else piece
                    source = Path(MULDJORD) / "samples" / piece / f"{take}-{stem}.flac"
                name = f"{pitch}-{drum}-v{low}-{index}"
                encode(work / source, bank / name, level + delta)
                samples.append(
                    {
                        "name": name,
                        "pitch": pitch,
                        "minVelocity": low,
                        "maxVelocity": high,
                        "ogg": f"drums/{name}.ogg",
                        "mp3": f"drums/{name}.mp3",
                        "sourceFile": source.as_posix(),
                    }
                )
    manifest = AUDIO / "manifest.json"
    catalog = json.loads(manifest.read_text())
    catalog["instruments"]["drums"] = {
        "name": "Ossia Acoustic Drums",
        "license": "CC-BY-SA-3.0",
        "licenseUrl": "https://creativecommons.org/licenses/by-sa/3.0/",
        "processing": (
            "Selected, remapped and level-balanced acoustic hits with three velocity layers. "
            "MIDI 40 uses an acoustic snare edge. Trimmed pre-roll, faded tails up to 10 s "
            "and encoded as 44.1 kHz OGG Vorbis and MP3. Matches rotate in manifest order."
        ),
        "sources": SOURCES,
        "range": [min(row[0] for row in KIT), max(row[0] for row in KIT)],
        "mapping": "exact",
        "oneShot": True,
        "chokeGroups": [{"targets": [46], "triggers": [42, 44], "fadeMs": 12}],
        "samples": samples,
    }
    shutil.copytree(bank, AUDIO / "drums", dirs_exist_ok=True)
    manifest.write_text(json.dumps(catalog, indent=2, ensure_ascii=False) + "\n")
    subprocess.run(
        ["pnpm", "exec", "vp", "fmt", str(manifest)], cwd=AUDIO.parents[3], check=True
    )
    print(
        f"{len(samples)} takes, {sum(p.stat().st_size for p in bank.iterdir()) / 2**20:.2f} MiB"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "cache", type=Path, help="download directory outside the public assets"
    )
    cache = parser.parse_args().cache.resolve()
    if cache == AUDIO or AUDIO in cache.parents:
        parser.error("source archives must stay outside the packaged audio directory")
    cache.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as temp:
        prepare(cache, Path(temp))
