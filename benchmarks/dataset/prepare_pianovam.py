"""Derive a 30-second PianoVAM excerpt from the pinned audio/MIDI pair."""

import hashlib
import json
from pathlib import Path
import wave

from catalog import ROOT, selected, target_path, valid


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        while chunk := stream.read(1024 * 1024):
            sha.update(chunk)
    return sha.hexdigest()


def main():
    root = ROOT / "data"
    entries = selected(ROOT / "manifest.json", ["pianovam"])
    if any(not valid(target_path(root, entry), entry) for entry in entries):
        raise ValueError("PianoVAM source files are missing or mismatched")
    source = root / "benchmark/pianovam/Audio/2024-02-14_19-10-09.wav"
    target = root / "benchmark/pianovam/derived/2024-02-14_19-10-09-first30.wav"
    target.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(source), "rb") as wav:
        if wav.getnframes() < 30 * wav.getframerate():
            raise ValueError("source is shorter than 30 seconds")
        params = wav.getparams()
        frames = wav.readframes(30 * wav.getframerate())
    import io
    encoded = io.BytesIO()
    with wave.open(encoded, "wb") as wav:
        wav.setparams(params)
        wav.writeframes(frames)
    data = encoded.getvalue()
    if target.exists() and target.read_bytes() != data:
        raise ValueError("refusing to overwrite a different derived excerpt")
    target.write_bytes(data)
    reference = root / "benchmark/pianovam/MIDI/2024-02-14_19-10-09.mid"
    labels = root / "benchmark/pianovam/TSV/2024-02-14_19-10-09.tsv"
    case = {"id": "pianovam-2024-first30", "group": "real-performance", "split": "development",
            "modelService": "mobimml-piano", "midiNotation": {"engine": "ossia", "beatSource": "midi"},
            "authorNoteLabelsFormat": "pianovam-tsv",
            "files": {"input": {"path": target.relative_to(root).as_posix(), "sha256": digest(target)},
                      "performance_reference": {"path": reference.relative_to(root).as_posix(), "sha256": digest(reference)},
                      "author_note_labels": {"path": labels.relative_to(root).as_posix(), "sha256": digest(labels)}}}
    manifest = ROOT.parent / "cases/generated/pianovam/corpus.json"
    manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest.write_text(json.dumps([case], indent=2) + "\n")
    print("Prepared first 30 seconds; performance reference is clipped by the pipeline scorer")


if __name__ == "__main__":
    main()
