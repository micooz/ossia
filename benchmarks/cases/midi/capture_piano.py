"""Run each desktop piano import in isolation and retain its verified Beat This! output."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from beat_quality import digest


def capture(home, saved):
    """Link temporary worker files while they exist, without reading partial writes."""
    for peaks in home.glob("run/scratch/*/beats.json"):
        wave = peaks.with_name("recording.wav")
        if peaks.is_symlink() or wave.is_symlink():
            raise ValueError("unexpected scratch symlink")
        files = list(saved.glob("*.json"))
        try:
            if any(file.samefile(peaks) for file in files):
                continue
            index = len(files)
            os.link(peaks, saved / f"{index}.json")
            os.link(wave, saved / f"{index}.wav")
        except FileNotFoundError as error:
            raise ValueError("worker files disappeared during capture") from error


def verify(saved, target):
    """Require byte agreement across the initial import and confirmation pass."""
    files = sorted(saved.glob("*.json"))
    if len(files) != 2:
        raise ValueError(f"expected two worker outputs, observed {len(files)}")
    if digest(files[0]) != digest(files[1]):
        raise ValueError("different worker outputs")
    waves = [f.with_suffix(".wav") for f in files]
    with waves[0].open("rb") as a, waves[1].open("rb") as b:
        audio = hashlib.file_digest(a, "sha256").hexdigest()
        if audio != hashlib.file_digest(b, "sha256").hexdigest():
            raise ValueError("different synthesized recordings")
    json.loads(files[0].read_bytes())
    with target.open("xb") as output:
        output.write(files[0].read_bytes())
    return dict(activations_sha256=digest(target), recording_sha256=audio, observations=len(files))


def run_case(args, case):
    """Wrap the standard runner in a dedicated temporary directory for one performance."""
    key = case["id"]
    root = args.output_dir / "desktop" / key
    manifest = args.output_dir / "manifests" / (key + ".json")
    manifest.write_text(json.dumps([case], indent=2) + "\n")
    command = [sys.executable, Path(__file__).resolve().parents[1] / "run.py",
               "--manifest", manifest, "--output-dir", root, "--converter", "lilypond"]
    for name in ("data_dir", "port", "cli", "beat_model_dir", "static", "engine"):
        if (value := getattr(args, name)) is not None:
            command.extend(["--" + name.replace("_", "-"), str(value)])
    with tempfile.TemporaryDirectory(dir=args.output_dir) as tmp:
        saved = Path(tmp) / "saved"
        saved.mkdir()
        env = dict(os.environ, TMPDIR=tmp, TMP=tmp, TEMP=tmp)
        with subprocess.Popen(command, env=env) as process:
            while process.poll() is None:
                for home in Path(tmp).glob("ossia-notation-benchmark-*"):
                    capture(home, saved)
                time.sleep(0.05)
        if process.returncode:
            raise ValueError(f"desktop run exited with {process.returncode}")
        results = root / "results.json"
        report = json.loads(results.read_bytes())
        [row] = report["cases"]
        if (report["manifest_sha256"] != digest(manifest) or row["id"] != key
                or row["status"] != "ok" or row["input_sha256"]["input"] != case["files"]["input"]["sha256"]):
            raise ValueError("unexpected desktop result")
        info = verify(saved, args.output_dir / "activations" / (key + ".json"))
        return dict(results_sha256=digest(results), **info)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("manifest", "data-dir", "output-dir", "cli", "beat-model-dir", "static", "engine"):
        parser.add_argument("--" + name, type=Path, required=name not in ("static", "engine"))
    parser.add_argument("--port", type=int, default=18628)
    args = parser.parse_args()
    args.output_dir = args.output_dir.resolve()
    cases = json.loads(args.manifest.read_bytes())
    ids = [c["id"] for c in cases]
    if (not cases or len(set(ids)) != len(ids) or any(not k or k == ".." or Path(k).name != k for k in ids)
            or any(c.get("midiNotation") != {"engine": "ossia", "beatSource": "beat-this"}
                   or c.get("instrument") != "piano" or "modelService" in c for c in cases)):
        parser.error("expected a manifest of distinct Beat This! piano MIDI cases")
    args.output_dir.mkdir(parents=True)
    for folder in ("desktop", "activations", "manifests"):
        (args.output_dir / folder).mkdir()
    rows = []
    for case in cases:
        try:
            rows.append(dict(id=case["id"], **run_case(args, case)))
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            rows.append(dict(id=case["id"], failure=str(error)))
        report = dict(manifest_sha256=digest(args.manifest), capture_sha256=digest(Path(__file__)), cases=rows)
        (args.output_dir / "captures.json").write_text(json.dumps(report, indent=2) + "\n")
    if any("failure" in row for row in rows):
        raise SystemExit("incomplete captures, see captures.json")


if __name__ == "__main__":
    main()
