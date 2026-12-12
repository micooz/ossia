"""Write a portable, sanitized summary from one or more completed runs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile

from compare import compare, load_run


def summary(label, path):
    manifest, results = load_run(path)
    fields = ("route", "commit", "tracked_diff_sha256", "cli_sha256", "engine_resources_sha256",
              "cases_sha256", "sample_catalog_sha256", "runner_sha256", "backend_helper_sha256", "scorer_sha256",
              "pitch_scorer_sha256", "midi_reader_sha256", "input_deriver_sha256", "service",
              "reimport_converter", "roundtrip_sha256", "audit_sha256", "structure_scorer_sha256",
              "converter", "input_mode", "model_revision_directory", "tessdata_sha256",
              "enhancement_revision", "enhancement_sha256", "os", "machine", "python", "mido", "pillow")
    models = manifest.get("model_sha256", {})
    tree_hash = hashlib.sha256(json.dumps(models, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    cases = []
    for row in results["cases"]:
        case = {key: row[key] for key in ("id", "split", "status", "stage", "input_mode", "input_sha256",
                "derived_input_sha256", "enhanced_input_sha256", "reference_measure_numbers", "import_status",
                "document_created", "models_used", "recognized_sha256", "recognized_measure_counts", "metrics",
                "edit_source_roundtrip") if key in row}
        if "roundtrip" in row:
            case["roundtrip"] = {key: value for key, value in row["roundtrip"].items()
                                 if key in ("status", "checks", "notes", "playback_notes")}
        if "playback" in row:
            case["playback"] = {key: value for key, value in row["playback"].items()
                                if key in ("notes", "reference_notes", "zero_duration_notes_excluded", "metrics",
                                           "reference_status", "reference_preparation")}
        case["exports"] = {name: {key: value for key, value in details.items() if key in ("sha256", "bytes", "status")}
                           for name, details in row.get("exports", {}).items()}
        initial = path / row["id"] / "import-initial.json"
        if initial.exists():
            error = json.loads(initial.read_text()).get("error")
            if error:
                detail = error.get("detail")
                case["import_error"] = {"code": error.get("code"), "reason": detail.get("reason") if isinstance(detail, dict) else None}
        confirmed = path / row["id"] / "import-confirmed.json"
        if confirmed.exists():
            error = json.loads(confirmed.read_text()).get("error")
            if error:
                case["confirmation_error"] = {"code": error.get("code")}
        cases.append(case)
    return {"label": label, "provenance": {key: manifest.get(key) for key in fields},
            "untracked_files_present": bool(manifest.get("untracked_file_sha256")),
            "model_file_manifest_sha256": tree_hash, "model_file_count": len(models),
            "model_files": models if len(models) <= 10 else {},
            "totals": {k: v for k, v in results.items() if k != "cases"}, "cases": cases}


def write_report(path, data):
    text = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
    name = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as stream:
            name = stream.name
            stream.write(text)
        os.replace(name, path)
    finally:
        if name and os.path.exists(name):
            os.unlink(name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", nargs=2, action="append", required=True, metavar=("LABEL", "DIRECTORY"))
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--require-comparable", action="store_true", help="Require a controlled comparison before writing")
    args = parser.parse_args()
    if len({label for label, _ in args.run}) != len(args.run):
        parser.error("run labels must be unique")
    data = {"schema_version": 1, "runs": [summary(label, Path(directory)) for label, directory in args.run]}
    if args.require_comparable:
        if len(args.run) < 2:
            parser.error("--require-comparable requires at least two runs")
        result = compare({label: load_run(Path(directory)) for label, directory in args.run})
        if not result["comparable"]:
            raise ValueError(f"runs are not comparable: {result['issues']}")
        data["comparison"] = {"comparable": True, "mode": result["mode"],
                              "comparison_fields": result["comparison_fields"],
                              "comparator_sha256": hashlib.sha256(Path(__file__).with_name("compare.py").read_bytes()).hexdigest()}
    write_report(args.output, data)


if __name__ == "__main__":
    main()
