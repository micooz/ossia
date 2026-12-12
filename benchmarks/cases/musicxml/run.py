#!/usr/bin/env python3
"""Compare the two shipping MusicXML converters against focused fixtures."""

import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from fractions import Fraction
from datetime import datetime, timezone
import sys

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[3]
from audit import evaluate

FIXTURES = ROOT / "tests/fixtures/musicxml-conversion"
PROBE = ROOT / "packages/ossia-engine/src/musicxml"
MARKERS = {
    "lyrics": ('"Hello"', "Hello"),
    "repeat": (r"\repeat", r"\repeat"),
    "dynamics": (r"\\p(?![A-Za-z])", r"\\p(?![A-Za-z])"),
    "pedal": (r"\sustainOn", r"\sustainOn"),
    "slur": ("(", "("),
    "staccato": (r"\staccato", "-."),
}


def run(command, directory):
    return subprocess.run(command, cwd=directory, capture_output=True, text=True, timeout=180)


def checks_pass(results):
    if not results:
        return False
    for row in results:
        audit = row.get("audit", {})
        if (row["convert_exit"] or row.get("probe_exit") != 0 or not audit
            or audit["source_notes"] != audit["dest_notes"]
            or audit["source_notes"] != audit["duration_and_onset_match"]
            or audit["source_notes"] != audit["voice_matched_notes_per_measure"]
            or audit["voice_unchecked_measures"]
            or audit["ties_source"] != audit["ties_dest"]
            or audit["ties_source"] != audit["ties_matched"]
            or audit["source_clefs_including_initial"] != audit["clefs_matched"]
            or audit["source_clefs_including_initial"] != audit["dest_clefs_including_initial_mapped"]
            or audit["unmapped_dest_clef_staffs"]
            or not row.get("overlapping_slurs", True)
            or not all(row.get("feature_markers", {}).values())):
            return False
    return True


def report_cases(results):
    fields = ("sha256", "converter", "convert_exit", "convert_error_kind", "probe_exit", "feature_markers",
              "probe_rejections", "audit", "overlapping_slurs")
    return [{"fixture": Path(row["input"]).name, **{k: row[k] for k in fields if k in row}}
            for row in results]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_report(path, report):
    contents = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
    name = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as stream:
            name = stream.name
            stream.write(contents)
        os.replace(name, path)
    finally:
        if name and os.path.exists(name):
            os.unlink(name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--desktop", required=True, type=Path, help="Built ossia-desktop executable")
    parser.add_argument("--lilypond-bin", required=True, type=Path, help="Bundled LilyPond bin directory")
    parser.add_argument("--output", type=Path, help="Write JSON results here")
    parser.add_argument("--report", type=Path, help="Replace a sanitized, provenance-bearing summary")
    parser.add_argument("--check", action="store_true", help="Fail if measured events or required feature markers do not match")
    parser.add_argument("--only-inputs", action="store_true", help="Use only the explicitly supplied inputs")
    parser.add_argument("inputs", nargs="*", type=Path, help="Additional MusicXML files")
    args = parser.parse_args()
    if args.report and not args.output:
        parser.error("--report requires --output to retain the complete results")
    if args.report and args.output.resolve() == args.report.resolve():
        parser.error("--report and --output must be different files")
    desktop = args.desktop.resolve(strict=True)
    lilypond = (args.lilypond_bin / "lilypond").resolve(strict=True)
    lilypond_converter = (args.lilypond_bin / "musicxml2ly").resolve(strict=True)
    inputs = ([] if args.only_inputs else sorted(FIXTURES.glob("*.musicxml"))) + [p.resolve(strict=True) for p in args.inputs]
    if not inputs:
        parser.error("at least one MusicXML input is required")
    if args.report:
        diff = subprocess.check_output(["git", "diff", "HEAD", "--binary"], cwd=ROOT)
        provenance = {
            "measured_on": datetime.now(timezone.utc).isoformat(),
            "commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
            "worktree_dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], cwd=ROOT)),
            "tracked_diff_sha256": hashlib.sha256(diff).hexdigest(),
            "executable_sha256": digest(desktop), "lilypond_sha256": digest(lilypond),
            "musicxml2ly_sha256": digest(lilypond_converter),
            "engine_resources_sha256": digest(args.lilypond_bin.resolve().parent / "resources.json"),
            "runner_sha256": digest(Path(__file__)), "audit_sha256": digest(ROOT / "benchmarks/cases/musicxml/audit.py"),
            "probe_sha256": {name: digest(PROBE / name) for name in ("extract.ily", "tablature.ily")},
            "platform": platform.platform(), "machine": platform.machine(), "python": platform.python_version(),
        }
    results = []
    with tempfile.TemporaryDirectory(prefix="ossia-xml-benchmark-") as root:
        for index, source in enumerate(inputs):
            for method in ("ossia", "lilypond"):
                directory = Path(root) / str(index) / method
                directory.mkdir(parents=True)
                shutil.copyfile(source, directory / "input.musicxml")
                for name in ("extract.ily", "tablature.ily"):
                    shutil.copyfile(PROBE / name, directory / name)
                command = [str(desktop), "__musicxml_worker"] if method == "ossia" else [str(lilypond_converter), "-o", "converted.ly", "input.musicxml"]
                converted = run(command, directory)
                row = {"input": str(source), "sha256": hashlib.sha256(source.read_bytes()).hexdigest(), "converter": method, "convert_exit": converted.returncode, "convert_log": converted.stderr.strip()}
                if converted.returncode and "DurationException" in converted.stderr:
                    row["convert_error_kind"] = "duration-exception"
                results.append(row)
                generated = directory / "converted.ly"
                if converted.returncode or not generated.exists():
                    continue
                text = generated.read_text()
                if source.name == "expressions.musicxml":
                    row["feature_markers"] = {
                        name: (bool(re.search(markers[method == "lilypond"], text))
                               if name == "dynamics" else markers[method == "lilypond"] in text)
                        for name, markers in MARKERS.items()
                    }
                (directory / "score.ly").write_text(text)
                (directory / "probe.ly").write_text('\\version "2.26.0"\n\\include "extract.ily"\n\\include "score.ly"\n')
                probe = run([str(lilypond), "-dno-print-pages", "probe.ly"], directory)
                row.update(probe_exit=probe.returncode, probe_log=probe.stderr.strip())
                if probe.returncode == 0 and (directory / "notation.jsonl").exists():
                    events = [json.loads(line) for line in (directory / "notation.jsonl").read_text().splitlines()]
                    if source.name == "overlapping-slurs.musicxml" and method == "ossia":
                        pairs = {}
                        lines = text.splitlines()
                        slurs = [event for event in events if event[0] == "slur-event"]
                        for event in slurs:
                            line = lines[event[3][0] - 1]
                            match = re.search(r"\\=(\d+)[()]", line)
                            if match:
                                pairs.setdefault(match.group(1), []).append(
                                    (Fraction(*event[2][0]), event[4][0])
                                )
                        expected = {
                            ((Fraction(0), -1), (Fraction(1, 2), 1)),
                            ((Fraction(0), -1), (Fraction(3, 4), 1)),
                            ((Fraction(1, 4), -1), (Fraction(3, 4), 1)),
                            ((Fraction(1, 2), -1), (Fraction(1), 1)),
                        }
                        row["overlapping_slurs"] = (
                            len(slurs) == 8
                            and len(pairs) == 4
                            and {tuple(pair) for pair in pairs.values()} == expected
                            and "warning:" not in probe.stderr.lower()
                        )
                    row["probe_rejections"] = [event for event in events if event[0] == "reject"]
                    if not row["probe_rejections"]:
                        try:
                            row["audit"] = evaluate(directory)
                        except (ValueError, KeyError, TypeError, IndexError) as error:
                            row["audit_error"] = str(error)
    data = json.dumps(results, indent=2, ensure_ascii=False)
    if args.output:
        args.output.write_text(data + "\n")
    print(data, flush=True)
    passed = checks_pass(results)
    if args.report:
        write_report(args.report, {"schema_version": 1, **provenance,
                                   "check_passed": passed, "cases": report_cases(results)})
    print("OSSIA_BENCHMARK_FINISHED", file=sys.stderr, flush=True)
    if args.check and not passed:
        sys.exit(1)


if __name__ == "__main__":
    main()
