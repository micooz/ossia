"""Publish a provenance-bearing OMR dataset pilot summary."""

import argparse
import hashlib
import json
from pathlib import Path


def summarize(runs):
    output = []
    labels = set()
    for label, directory in runs:
        if label in labels:
            raise ValueError(f"duplicate run label: {label}")
        labels.add(label)
        directory = Path(directory)
        result = json.loads((directory / "results.json").read_text())
        provenance = json.loads((directory / "manifest.json").read_text())
        cases = result["cases"]
        if result["requested"] != len(cases) or result["attempted"] != len(cases):
            raise ValueError(f"incomplete run: {directory}")
        if [case["id"] for case in cases] != provenance.get("input_ids"):
            raise ValueError(f"case identities differ from provenance: {directory}")
        if any(case.get("status") not in ("ok", "error") for case in cases):
            raise ValueError(f"nonterminal case: {directory}")
        for case in cases:
            for name, expected in (("recognized.musicxml", case.get("recognized_sha256")),
                                   ("final.musicxml", case.get("exports", {}).get("musicxml", {}).get("sha256")),
                                   ("playback.mid", case.get("exports", {}).get("midi", {}).get("sha256"))):
                if expected:
                    path = directory / case["id"] / name
                    if hashlib.sha256(path.read_bytes()).hexdigest() != expected:
                        raise ValueError(f"artifact hash mismatch: {path}")
            if isinstance(case.get("error"), str) and len(case["error"]) > 500:
                case["error"] = case["error"][:500] + "… [truncated; see original run]"
        output.append({"label": label, "provenance": provenance, "cases": cases,
                       "totals": {key: result[key] for key in ("requested", "attempted", "completed")}})
    return {"version": 1, "runs": output}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="append", nargs=2, required=True, metavar=("LABEL", "DIRECTORY"))
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    result = summarize(args.run)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
