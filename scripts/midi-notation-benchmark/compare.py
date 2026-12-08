"""Compare runs only when the score, input and notation options match."""

import argparse
import hashlib
import json
from pathlib import Path


def comparable(before, after):
    roles = ("input", "reference_midi", "reference_visual")
    return (all(before["files"][role]["sha256"] == after["files"][role]["sha256"] for role in roles)
            and before.get("midiNotation", {"engine": "ossia", "beatSource": "midi"}) == after.get("midiNotation", {"engine": "ossia", "beatSource": "midi"}))


def compare(before, after, before_manifest, after_manifest):
    if before.get("metrics_sha256") != after.get("metrics_sha256"):
        raise ValueError("runs use different metric implementations; rescore both first")
    left_cases = {case["id"]: case for case in before_manifest}
    right_cases = {case["id"]: case for case in after_manifest}
    left_rows = {case["id"]: case for case in before["cases"]}
    rows = []
    for new in after["cases"]:
        name = new["id"]
        old = left_rows.get(name)
        row = {"id": name, "before_status": old.get("status") if old else None, "after_status": new["status"]}
        beat_mode = right_cases[name].get("midiNotation", {}).get("beatSource") == "beat-this"
        different_model = beat_mode and before.get("beat_model_sha256") != after.get("beat_model_sha256")
        if old and (not comparable(left_cases[name], right_cases[name]) or different_model):
            row["comparable"] = False
        elif old:
            row["comparable"] = True
            for key in ("pitch_multiset", "onset", "onset_and_duration", "onset_strict", "onset_and_duration_strict"):
                a = old.get("metrics", {}).get(key, {}).get("f1")
                b = new.get("metrics", {}).get(key, {}).get("f1")
                row[key] = {"before": a, "after": b, "delta": b-a if a is not None and b is not None else None}
            row["guitar_ledger_estimate"] = {"before": old.get("guitar_ledger_estimate"), "after": new.get("guitar_ledger_estimate")}
        rows.append(row)
    return rows


def main():
    parser = argparse.ArgumentParser()
    for arg in ("before", "after", "before-manifest", "after-manifest", "output"):
        parser.add_argument(f"--{arg}", required=True, type=Path)
    args = parser.parse_args()
    if args.output.exists():
        raise SystemExit("refusing to overwrite a comparison")
    values = [json.loads(path.read_text()) for path in (args.before, args.after, args.before_manifest, args.after_manifest)]
    for result, manifest in ((values[0], args.before_manifest), (values[1], args.after_manifest)):
        if result.get("manifest_sha256") != hashlib.sha256(manifest.read_bytes()).hexdigest():
            raise SystemExit(f"manifest does not match run: {manifest}")
    rows = compare(*values)
    args.output.write_text(json.dumps(rows, indent=2, ensure_ascii=False) + "\n")
    for row in rows:
        print(row["id"], row["before_status"], "→", row["after_status"], row.get("onset_and_duration", {}))


if __name__ == "__main__":
    main()
