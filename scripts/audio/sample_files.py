"""Source verification and dual-format encoding for optional sound packs."""

import hashlib
import subprocess

import imageio_ffmpeg
import numpy as np
import soundfile as sf

RATE = 44100


def fetch(path, url, sha256):
    if not path.exists():
        subprocess.run(["curl", "-fLsS", "--retry", "2", "-o", path, url], check=True)
    with path.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != sha256:
            raise ValueError(f"Source checksum mismatch for {path}")
    return path


def write_sample(data, destination, *, ogg_quality=8, mp3_quality=0):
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
            str(ogg_quality),
            destination.with_suffix(".ogg"),
            "-bitexact",
            "-c:a",
            "libmp3lame",
            "-q:a",
            str(mp3_quality),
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
