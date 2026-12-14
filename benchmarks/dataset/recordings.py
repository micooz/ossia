"""Recover the pinned piano excerpts and performance MIDI from public ZIPs."""

from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

from catalog import ROOT, digest, target_path
from fetch_kraisler import RangeReader

ARCHIVES = {
    "smd": ("https://zenodo.org/api/records/13753319/files/SMD-piano_v2.zip/content", 3221582754),
    "maestro-asap": ("https://storage.googleapis.com/magentadata/datasets/maestro/v2.0.0/maestro-v2.0.0.zip",
                     109945081707),
}


def pairs(group):
    records = json.loads((ROOT / "metadata" / group / "recordings.json").read_text())
    if group == "smd":
        for row in records:
            name = row["piece"]
            yield name, "wav_22050_mono/" + name + "_", "midi/" + name + "_", row["audio_sha256"], row["midi_sha256"]
    else:
        for name, row in records.items():
            wav = "maestro-v2.0.0/" + row["audio"]
            yield name, wav, wav.removesuffix(".wav") + ".midi", row["audio.wav_sha256"], row["performance.mid_sha256"]


def excerpt(archive, member, output):
    # The first 60 s of 48 kHz stereo PCM16 fit in 12 MB. Bound the transfer
    # even when the selected performance lasts many minutes.
    with archive.open(member) as source:
        prefix = source.read(16 * 1024 * 1024)
    subprocess.run(["ffmpeg", "-v", "error", "-i", "pipe:0", "-t", "60", "-ar", "16000",
                    "-ac", "1", str(output)], input=prefix, check=True)


def run(group, data_dir, verify=False):
    with ExitStack() as stack:
        archive = None
        for name, wav, midi, wav_hash, midi_hash in pairs(group):
            for filename, source, expected in (("performance.mid", midi, midi_hash), ("audio.wav", wav, wav_hash)):
                target = target_path(data_dir, {"path": f"audio/{group}/{name}/{filename}"})
                if target.exists() or verify:
                    if not target.is_file() or digest(target) != expected:
                        raise ValueError(f"missing or mismatched: {target}")
                    continue
                if archive is None:
                    archive = stack.enter_context(zipfile.ZipFile(RangeReader(*ARCHIVES[group])))
                member = source
                if group == "smd":
                    matches = [p for p in archive.namelist() if p.startswith(source) and p.endswith(target.suffix)]
                    if len(matches) != 1:
                        raise ValueError(f"expected one archive member for {source}")
                    member, = matches
                target.parent.mkdir(parents=True, exist_ok=True)
                with tempfile.TemporaryDirectory(dir=target.parent) as temp:
                    output = Path(temp) / filename
                    if filename == "audio.wav":
                        excerpt(archive, member, output)
                    else:
                        with archive.open(member) as stream:
                            output.write_bytes(stream.read(4 * 1024 * 1024))
                    if digest(output) != expected:
                        raise ValueError(f"SHA-256 mismatch for {target}. Check the source and FFmpeg build.")
                    os.link(output, target)
            print(f"Verified {group} {name}", flush=True)
