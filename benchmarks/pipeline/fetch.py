"""Fetch only pinned corpus files, checking the content after archive extraction."""

import argparse
import hashlib
import io
import json
import subprocess
import tempfile
import urllib.request
import zipfile
from pathlib import Path

from derive import add_program, guitarset_jams, score_track, urmp_notes


def fetch_corpus(manifest, root, cli=None, muscriptor_dir=None):
    root.mkdir(parents=True, exist_ok=True)
    root = root.resolve()
    cases = json.loads(manifest.read_text())
    for case in cases:
        files = case["files"]
        visiting = set()

        def get(role):
            if role in visiting:
                raise ValueError("cyclic corpus derivation")
            info = files[role]
            target = (root / info["path"]).resolve()
            if not target.is_relative_to(root):
                raise ValueError("corpus path escapes data directory")
            if target.is_file() and hashlib.sha256(target.read_bytes()).hexdigest() == info["sha256"]:
                return target
            if target.exists():
                raise ValueError(f"existing file has unexpected content: {target}")
            visiting.add(role)
            if "derived" in info:
                rule = info["derived"]
                source = get(rule["source"]).read_bytes()
                kind = rule.get("kind", "add_program")
                if kind == "add_program":
                    data = add_program(source, rule["program"])
                elif kind == "urmp_notes":
                    data = urmp_notes(source, rule["program"])
                elif kind == "guitarset_jams":
                    data = guitarset_jams(source)
                elif kind == "score_track":
                    data = score_track(source, rule["track"])
                elif kind == "muscriptor":
                    if cli is None or muscriptor_dir is None:
                        raise ValueError("model-generated input requires --cli and --muscriptor-dir")
                    for name, expected in rule["model_files"].items():
                        if hashlib.sha256((muscriptor_dir / name).read_bytes()).hexdigest() != expected:
                            raise ValueError(f"MuScriptor model hash mismatch: {name}")
                    with tempfile.TemporaryDirectory(prefix="ossia-model-eval-") as directory:
                        audio = Path(directory) / "input.wav"
                        midi = Path(directory) / "output.mid"
                        audio.write_bytes(source)
                        command = [str(cli), "__audio_worker", "muscriptor", rule["variant"], str(muscriptor_dir), str(audio), str(midi), json.dumps(rule["instruments"])]
                        subprocess.run(command, check=True, timeout=1800)
                        data = midi.read_bytes()
                else:
                    raise ValueError(f"unknown derivation: {kind}")
            else:
                req = urllib.request.Request(info["url"], headers={"User-Agent": "Ossia notation benchmark"})
                with urllib.request.urlopen(req, timeout=60) as response:
                    data = response.read(128 * 1024 * 1024 + 1)
                if len(data) > 128 * 1024 * 1024:
                    raise ValueError("corpus download exceeds 128 MiB")
                if "member" in info:
                    with zipfile.ZipFile(io.BytesIO(data)) as archive:
                        entry = archive.getinfo(info["member"])
                        if entry.file_size > 128 * 1024 * 1024:
                            raise ValueError("corpus archive member exceeds 128 MiB")
                        data = archive.read(entry)
            if hashlib.sha256(data).hexdigest() != info["sha256"]:
                raise ValueError(f"download SHA-256 mismatch: {case['id']} / {role}")
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            visiting.remove(role)
            print(case["id"], role, target, flush=True)
            return target

        for role in files:
            get(role)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--data-dir", type=Path, required=True)
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--muscriptor-dir", type=Path)
    args = parser.parse_args()
    fetch_corpus(args.manifest, args.data_dir, args.cli.resolve() if args.cli else None, args.muscriptor_dir.resolve() if args.muscriptor_dir else None)


if __name__ == "__main__":
    main()
