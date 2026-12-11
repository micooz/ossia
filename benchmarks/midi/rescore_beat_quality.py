"""Recompute beat diagnostics from hash-verified retained worker outputs."""

import argparse
import json
from pathlib import Path
import wave

from beat_quality import digest, match, reference_beats


def rescore(manifest, data, run):
    raw = json.loads((run / "results.json").read_text())
    if digest(manifest) != raw["manifest_sha256"]:
        raise ValueError("manifest differs from run")
    definitions = json.loads(manifest.read_text())
    if [case["id"] for case in definitions] != [row["id"] for row in raw["cases"]]:
        raise ValueError("run is incomplete or reordered")
    for case, row in zip(definitions, raw["cases"]):
        if row["status"] != "ok":
            continue
        paths = {}
        for role in ("input", "annotations"):
            path = (data / case["files"][role]["path"]).resolve()
            expected = case["files"][role]["sha256"]
            if (not path.is_relative_to(data.resolve()) or digest(path) != expected
                    or row.get("input_sha256", {}).get(role) != expected):
                raise ValueError(f"input mismatch: {case['id']} / {role}")
            paths[role] = path
        artifact = run / case["id"] / "beats.json"
        if digest(artifact) != row.get("artifact_sha256"):
            raise ValueError(f"beat artifact mismatch: {case['id']}")
        with wave.open(str(paths["input"]), "rb") as wav:
            duration = wav.getnframes() / wav.getframerate()
        reference, downbeats = reference_beats(paths["annotations"], duration)
        output = json.loads(artifact.read_text())
        row["beats"] = match(reference, output["beats"])
        row["downbeats"] = match(downbeats, output["downbeats"])
    raw["rescoring"] = {"script_sha256": digest(Path(__file__)),
                        "scorer_sha256": digest(Path(__file__).with_name("beat_quality.py")),
                        "original_artifact_hashes_verified": True}
    return raw


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("manifest", "data-dir", "run-dir", "output"):
        parser.add_argument(f"--{argument}", type=Path, required=True)
    args = parser.parse_args()
    result = rescore(args.manifest.resolve(), args.data_dir.resolve(), args.run_dir.resolve())
    with args.output.open("x", encoding="utf-8") as stream:
        json.dump(result, stream, indent=2, ensure_ascii=False)
        stream.write("\n")
