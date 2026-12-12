"""Compare compatible WAV-to-score runs using performance-event metrics."""

import argparse
import hashlib
import json
from pathlib import Path
from comparison import provenance


def compare(before, after, before_manifest, after_manifest, vary=()):
    left_definitions = {case["id"]: case for case in before_manifest}
    right_definitions = {case["id"]: case for case in after_manifest}
    if len(left_definitions) != len(before_manifest) or len(right_definitions) != len(after_manifest):
        raise ValueError("duplicate case IDs in manifest")
    left = {case["id"]: case for case in before["cases"]}
    right = {case["id"]: case for case in after["cases"]}
    if len(left) != len(before["cases"]) or len(right) != len(after["cases"]):
        raise ValueError("duplicate case IDs in run")
    rows = []
    for name in sorted(left.keys() | right.keys() | left_definitions.keys() | right_definitions.keys()):
        old, new = left.get(name), right.get(name)
        row = {"id": name, "before_status": old.get("status") if old else None,
               "after_status": new.get("status") if new else None, "comparable": False,
               "mode": "paired-experiment" if vary else "strict"}
        rows.append(row)
        if not old or not new or name not in left_definitions or name not in right_definitions:
            row["reason"] = "case missing"
            continue
        a, b = left_definitions[name], right_definitions[name]
        roles = ("input", "performance_reference")
        matching_inputs = all(a["files"].get(role, {}).get("sha256") and
                              a["files"][role]["sha256"] == b["files"].get(role, {}).get("sha256") for role in roles)
        matching_options = all(a.get(key) == b.get(key) for key in ("audioOptions", "midiNotation"))
        notation = b.get("midiNotation") or {"engine": "ossia", "beatSource": "midi"}
        if notation.get("engine", "ossia") == "duet":
            model_key = "duet_model_sha256"
        elif notation.get("beatSource", "auto") in ("auto", "beat-this"):
            model_key = "beat_model_sha256"
        else:
            model_key = None
        issues, changes = provenance(before, after, ["audio_model_sha256"] + ([model_key] if model_key else []), vary)
        for run, case in ((before, old), (after, new)):
            if case.get("musicxmlConverter") != run.get("musicxml_converter") or not run.get("musicxml_converter"):
                issues.append("requested MusicXML converter differs or is missing")
            if case.get("status") == "ok" and case.get("report", {}).get("musicxmlConverter") != run.get("musicxml_converter"):
                issues.append("observed MusicXML converter differs or is missing")
        if "converter" in vary:
            a_transcription = old.get("artifact_sha256", {}).get("transcription.mid")
            b_transcription = new.get("artifact_sha256", {}).get("transcription.mid")
            if not a_transcription or a_transcription != b_transcription:
                issues.append("transcription artifacts differ or are unavailable")
        if not before.get("audio_metrics_sha256") or before.get("audio_metrics_sha256") != after.get("audio_metrics_sha256"):
            issues.append("audio_metrics_sha256 differs or missing")
        if not a.get("modelService") or not b.get("modelService"):
            issues.append("modelService missing")
        elif a["modelService"] != b["modelService"]:
            if "model" in vary and a.get("modelService") and b.get("modelService"):
                changes.append({"field": "modelService", "before": a["modelService"], "after": b["modelService"]})
            else:
                issues.append("modelService differs or missing")
        if before.get("audio_service") != a.get("modelService") or after.get("audio_service") != b.get("modelService"):
            issues.append("actual audio service missing or differs from requested service")
        old_runtime = (old.get("report", {}).get("audioModel") or {}).get("runtime")
        new_runtime = (new.get("report", {}).get("audioModel") or {}).get("runtime")
        if not old_runtime or not new_runtime or old_runtime != new_runtime:
            issues.append("audio runtime differs or missing")
        if not matching_inputs or not matching_options:
            issues.append("input, reference or options differ or missing")
        for result, definition in ((old, a), (new, b)):
            if any(result.get("input_sha256", {}).get(role) != definition["files"].get(role, {}).get("sha256")
                   or not result.get("input_sha256", {}).get(role) for role in roles):
                issues.append("observed input or reference hash missing or differs")
        row["changes"] = changes
        if issues:
            row["reason"] = "; ".join(issues)
            continue
        row["comparable"] = True
        for stage in ("transcription_metrics", "playback_performance_metrics"):
            row[stage] = {}
            for metric in ("onset", "onset_and_duration"):
                first = old.get(stage, {}).get(metric, {}).get("f1")
                second = new.get(stage, {}).get(metric, {}).get("f1")
                row[stage][metric] = {"before": first, "after": second,
                                      "delta": second - first if first is not None and second is not None else None}
        if old.get("pedal_reference_policy") and old.get("pedal_reference_policy") == new.get("pedal_reference_policy"):
            for stage, field in (("transcription_pedal_metrics", "reference_pedal_output_raw"),
                                 ("playback_pedal_metrics", "both_pedal_extended")):
                first = old.get(stage, {}).get(field, {}).get("onset_and_duration", {}).get("f1")
                second = new.get(stage, {}).get(field, {}).get("onset_and_duration", {}).get("f1")
                row[stage] = {"before": first, "after": second,
                              "delta": second - first if first is not None and second is not None else None}
        if old.get("author_frame_reference_sha256") and old.get("author_frame_reference_sha256") == new.get("author_frame_reference_sha256"):
            first = old.get("author_frame_metrics", {}).get("author_frame_output_raw", {}).get("onset_and_duration", {}).get("f1")
            second = new.get("author_frame_metrics", {}).get("author_frame_output_raw", {}).get("onset_and_duration", {}).get("f1")
            row["author_frame_metrics"] = {"before": first, "after": second,
                                           "delta": second - first if first is not None and second is not None else None}
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("before", "after", "before-manifest", "after-manifest", "output"):
        parser.add_argument(f"--{arg}", required=True, type=Path)
    parser.add_argument("--vary", action="append", choices=("model", "cli", "converter"), default=[], help="Explicitly permit this experimental change")
    args = parser.parse_args()
    if args.output.exists():
        raise SystemExit("refusing to overwrite a comparison")
    before, after = (json.loads(path.read_text()) for path in (args.before, args.after))
    manifests = []
    for result, path in ((before, args.before_manifest), (after, args.after_manifest)):
        data = path.read_bytes()
        if result.get("manifest_sha256") != hashlib.sha256(data).hexdigest():
            raise SystemExit(f"manifest does not match run: {path}")
        manifests.append(json.loads(data))
    rows = compare(before, after, *manifests, vary=args.vary)
    args.output.write_text(json.dumps(rows, indent=2, ensure_ascii=False) + "\n")
    raise SystemExit(1 if not rows or any(not row["comparable"] for row in rows) else 0)


if __name__ == "__main__":
    main()
