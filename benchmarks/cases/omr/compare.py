"""Compare service runs only when the common inputs and evaluator match."""

import argparse
import json
from pathlib import Path


def load_run(path):
    return (json.loads((path / "manifest.json").read_text()),
            json.loads((path / "results.json").read_text()))


def compare(runs, vary_cli=False):
    first = next(iter(runs.values()))[0]
    keys = ("cli_sha256", "engine_resources_sha256", "cases_sha256", "sample_catalog_sha256",
            "runner_sha256", "backend_helper_sha256", "scorer_sha256", "pitch_scorer_sha256", "midi_reader_sha256", "input_deriver_sha256",
            "input_mode", "converter", "os", "machine", "python", "mido", "pillow")
    issues = []
    changes = []
    baseline_cases = None
    output = {}
    for label, (manifest, result) in runs.items():
        if not manifest.get("model_sha256") or not manifest.get("model_revision_directory"):
            issues.append(f"{label}: model provenance missing")
        for key in keys:
            if not manifest.get(key) or not first.get(key):
                issues.append(f"{label}: incompatible or missing {key}")
            elif manifest[key] != first[key]:
                if key == "cli_sha256" and vary_cli:
                    changes.append({"run": label, "field": key, "before": first[key], "after": manifest[key]})
                else:
                    issues.append(f"{label}: incompatible or missing {key}")
        cases = {row["id"]: row for row in result["cases"]}
        if (len(cases) != len(result["cases"]) or result["attempted"] != result["requested"]
                or set(cases) != set(manifest["input_ids"])):
            issues.append(f"{label}: duplicate or incomplete cases")
        if any(not row.get("input_sha256") or not row.get("derived_input_sha256") for row in cases.values()):
            issues.append(f"{label}: input provenance missing")
        current = {ident: (case.get("input_sha256"), case.get("derived_input_sha256")) for ident, case in cases.items()}
        if baseline_cases is None:
            baseline_cases = current
        elif current != baseline_cases:
            issues.append(f"{label}: input, reference or derived bytes differ")
        if manifest.get("enhancement_sha256"):
            issues.append(f"{label}: enhanced input requires a separate paired analysis")
        output[label] = {"service": manifest["service"], "model_revision": manifest["model_revision_directory"],
                         "model_sha256": manifest["model_sha256"], "tessdata_sha256": manifest["tessdata_sha256"],
                         "totals": {k: v for k, v in result.items() if k != "cases"},
                         "cases": {ident: {k: row.get(k) for k in ("status", "stage", "error", "import_status", "exports", "metrics", "playback")}
                                   for ident, row in cases.items()}}
    return {"comparable": not issues, "mode": "paired-experiment", "issues": issues,
            "changes": changes, "comparison_fields": list(keys), "runs": output}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", nargs=2, action="append", metavar=("LABEL", "DIRECTORY"), required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--vary-cli", action="store_true", help="Explicitly compare different product executables")
    args = parser.parse_args()
    if len(args.run) < 2:
        parser.error("at least two runs are required")
    if len({label for label, _ in args.run}) != len(args.run):
        parser.error("run labels must be unique")
    result = compare({label: load_run(Path(directory)) for label, directory in args.run}, vary_cli=args.vary_cli)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with args.output.open("x") as output:
        json.dump(result, output, indent=2, ensure_ascii=False)
        output.write("\n")
    raise SystemExit(0 if result["comparable"] else 1)


if __name__ == "__main__":
    main()
