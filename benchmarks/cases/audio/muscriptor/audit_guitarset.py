"""Audit pinned GuitarSet mirror files against official annotation and audio."""

import argparse
import array
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys
import wave
import zipfile


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def samples(data):
    values = array.array("h")
    values.frombytes(data)
    if sys.byteorder != "little":
        values.byteswap()
    return values


def correlation(original, mirror, lag):
    cross = left = right = 0
    for i in range(max(0, -lag), min(len(original), len(mirror) - lag), 16):
        a, b = original[i], mirror[i + lag]
        cross += a * b
        left += a * a
        right += b * b
    if not left or not right:
        raise ValueError("audio has no energy")
    return cross / math.sqrt(left * right)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data-dir", type=Path, required=True)
    parser.add_argument("--official-audio-dir", type=Path, required=True)
    parser.add_argument("--official-annotations", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parent
    cases_path = root / "corpus-guitarset.json"
    cases = json.loads(cases_path.read_text())
    archive_bytes = args.official_annotations.read_bytes()
    if hashlib.md5(archive_bytes).hexdigest() != "b39b78e63d3446f2e54ddb7a54df9b10":
        raise ValueError("official annotation archive MD5 mismatch")
    version = subprocess.check_output(["ffmpeg", "-version"], text=True).splitlines()[0]
    rows = []
    with zipfile.ZipFile(args.official_annotations) as archive:
        names = archive.namelist()
        for case in cases:
            files = case["files"]
            annotation = args.data_dir / files["annotations"]["path"]
            matches = [name for name in names if Path(name).name == annotation.name]
            if len(matches) != 1 or archive.read(matches[0]) != annotation.read_bytes():
                raise ValueError(f"official annotation mismatch: {case['id']}")
            mirror = args.data_dir / files["input"]["path"]
            official = args.official_audio_dir / mirror.name
            if sha256(mirror.read_bytes()) != files["input"]["sha256"]:
                raise ValueError(f"mirror hash mismatch: {case['id']}")
            with wave.open(str(mirror), "rb") as stream:
                if (stream.getnchannels(), stream.getsampwidth(), stream.getframerate()) != (1, 2, 16000):
                    raise ValueError("mirror audio must be mono PCM16 at 16 kHz")
                actual = samples(stream.readframes(stream.getnframes()))
            converted = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(official),
                                                 "-ac", "1", "-ar", "16000", "-f", "s16le",
                                                 "-acodec", "pcm_s16le", "pipe:1"])
            expected = samples(converted)
            scores = [(correlation(expected, actual, lag), lag) for lag in range(-16, 17)]
            best, lag = max(scores)
            if abs(len(expected) - len(actual)) > 2 or lag != 0 or best < 0.995:
                raise ValueError(f"audio alignment differs: {case['id']}")
            rows.append({"id": case["id"], "annotation_sha256": sha256(annotation.read_bytes()),
                         "official_audio_sha256": sha256(official.read_bytes()),
                         "mirror_audio_sha256": sha256(mirror.read_bytes()),
                         "official_resampled_frames": len(expected), "mirror_frames": len(actual),
                         "best_lag_samples": lag, "correlation": best})
    result = {"corpus_sha256": sha256(cases_path.read_bytes()), "audit_sha256": sha256(Path(__file__).read_bytes()),
              "official_annotation_archive_sha256": sha256(archive_bytes), "ffmpeg": version, "cases": rows}
    args.output.write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
