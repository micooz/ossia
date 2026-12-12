"""Compare MIDI corpus runs when score, input and notation options match."""

import argparse
import hashlib
import json
from pathlib import Path
from comparison import provenance


def comparable(before, after):
    roles = ("input", "reference_midi", "reference_visual")
    return (all(before["files"].get(role, {}).get("sha256") and
                before["files"][role]["sha256"] == after["files"].get(role, {}).get("sha256") for role in roles)
            and before.get("midiNotation", {"engine": "ossia", "beatSource": "midi"}) == after.get("midiNotation", {"engine": "ossia", "beatSource": "midi"}))


def compare(before, after, before_manifest, after_manifest, vary=()):
    left_cases = {case["id"]: case for case in before_manifest}
    right_cases = {case["id"]: case for case in after_manifest}
    if len(left_cases) != len(before_manifest) or len(right_cases) != len(after_manifest):
        raise ValueError("duplicate case IDs in manifest")
    left_rows = {case["id"]: case for case in before["cases"]}
    right_rows = {case["id"]: case for case in after["cases"]}
    if len(left_rows) != len(before["cases"]) or len(right_rows) != len(after["cases"]):
        raise ValueError("duplicate case IDs in run")
    rows = []
    for name in sorted(left_rows.keys() | right_rows.keys() | left_cases.keys() | right_cases.keys()):
        old = left_rows.get(name)
        new = right_rows.get(name)
        row = {"id": name, "before_status": old.get("status") if old else None,
               "after_status": new.get("status") if new else None, "comparable": False,
               "mode": "paired-experiment" if vary else "strict"}
        if not old or not new or name not in left_cases or name not in right_cases:
            row["reason"] = "case missing"
            rows.append(row)
            continue
        notation = right_cases[name].get("midiNotation", {"engine": "ossia", "beatSource": "midi"})
        beat_mode = notation.get("engine", "ossia") == "ossia" and notation.get("beatSource", "auto") in ("auto", "beat-this")
        duet_mode = notation.get("engine") == "duet"
        model_key = "beat_model_sha256" if beat_mode else "duet_model_sha256" if duet_mode else None
        issues, changes = provenance(before, after, [model_key] if model_key else [], vary)
        for run, case in ((before, old), (after, new)):
            if case.get("musicxmlConverter") != run.get("musicxml_converter") or not run.get("musicxml_converter"):
                issues.append("requested MusicXML converter differs or is missing")
            if case.get("status") == "ok" and case.get("report", {}).get("musicxmlConverter") != run.get("musicxml_converter"):
                issues.append("observed MusicXML converter differs or is missing")
        row["changes"] = changes
        if not comparable(left_cases[name], right_cases[name]):
            issues.append("input, reference or notation differs")
        for result, definition in ((old, left_cases[name]), (new, right_cases[name])):
            if any(result.get("input_sha256", {}).get(role) != definition["files"].get(role, {}).get("sha256")
                   or not result.get("input_sha256", {}).get(role) for role in ("input", "reference_midi", "reference_visual")):
                issues.append("observed input or reference hash missing or differs")
        if issues:
            row["reason"] = "; ".join(issues)
        else:
            row["comparable"] = True
            for key in ("pitch_multiset", "onset", "onset_and_duration", "onset_strict", "onset_and_duration_strict"):
                a = old.get("metrics", {}).get(key, {}).get("f1")
                b = new.get("metrics", {}).get(key, {}).get("f1")
                row[key] = {"before": a, "after": b, "delta": b-a if a is not None and b is not None else None}
            row["guitar_ledger_estimate"] = {"before": old.get("guitar_ledger_estimate"), "after": new.get("guitar_ledger_estimate")}
        rows.append(row)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("before", "after", "before-manifest", "after-manifest", "output"):
        parser.add_argument(f"--{arg}", required=True, type=Path)
    parser.add_argument("--vary", action="append", choices=("model", "cli", "converter"), default=[], help="Explicitly permit this experimental change")
    args = parser.parse_args()
    if args.output.exists():
        raise SystemExit("refusing to overwrite a comparison")
    values = [json.loads(path.read_text()) for path in (args.before, args.after, args.before_manifest, args.after_manifest)]
    for result, manifest in ((values[0], args.before_manifest), (values[1], args.after_manifest)):
        if result.get("manifest_sha256") != hashlib.sha256(manifest.read_bytes()).hexdigest():
            raise SystemExit(f"manifest does not match run: {manifest}")
    rows = compare(*values, vary=args.vary)
    args.output.write_text(json.dumps(rows, indent=2, ensure_ascii=False) + "\n")
    for row in rows:
        print(row["id"], row["before_status"], "→", row["after_status"], row.get("onset_and_duration", {}))
    raise SystemExit(1 if not rows or any(not row["comparable"] for row in rows) else 0)


if __name__ == "__main__":
    main()
