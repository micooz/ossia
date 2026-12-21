#!/usr/bin/env python3
"""Compare the two shipping MusicXML converters against focused fixtures."""

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path
from fractions import Fraction
from datetime import datetime, timezone
import sys

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[3]
from audit import evaluate

FIXTURES = ROOT / "tests/fixtures/musicxml-conversion"
PROBE = ROOT / "packages/ossia-ly2xml/resources"


def run(command, directory):
    return subprocess.run(command, cwd=directory, capture_output=True, text=True, timeout=180)


def forward_audit(xml, events):
    """Check an isolated spacer without assuming a converter's default divisions."""
    forwards = xml.findall("./part/measure/forward")
    if len(forwards) != 1 or xml.find(".//note") is not None or xml.find(".//backup") is not None:
        return None
    units = xml.findtext(".//divisions")
    expected = Fraction(int(forwards[0].findtext("duration")), 4 * int(units)) if units else None
    skips = [(Fraction(*e[2][0]), Fraction(*e[4][0][0])) for e in events if e[0] == "skip"]
    ends = [Fraction(*e[2][0]) for e in events if e[0] == "end"]
    preserved = (len(ends) == 1 and ends[0] > 0 and skips == [(0, ends[0])]
                 and (expected is None or ends[0] == expected))
    return {"expected": str(expected) if expected is not None else None,
            "ends": list(map(str, ends)), "preserved": preserved}


def feature_markers(xml, events, text):
    checks = {}
    lyrics = {el.text for el in xml.findall(".//lyric/text") if el.text}
    if lyrics:
        checks["lyrics"] = lyrics <= {e[4][1] for e in events if e[0] == "lyric-event"}
    if xml.find(".//repeat") is not None:
        checks["repeat"] = any(e[0] == "volta-repeat-start-event" for e in events)
    if xml.find('.//pedal[@type="start"]') is not None:
        checks["pedal"] = r"\sustainOn" in text
    if xml.find(".//articulations/staccato") is not None:
        checks["staccato"] = any(e[0] == "articulation-event" and e[4][0] == "staccato" for e in events)
    dynamics = {el.tag for el in xml.findall(".//direction-type/dynamics/*")}
    if dynamics:
        checks["dynamics"] = dynamics <= {
            e[4][0] for e in events if e[0] == "dynamic" and (len(e[4]) < 2 or e[4][1])
        }
    if xml.find('.//octave-shift[@type="down"]') is not None or xml.find('.//octave-shift[@type="up"]') is not None:
        checks["ottava"] = any(e[0] == "ottava" and e[4][0] != 0 for e in events)
    return checks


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
            or ("forward" in row and not row["forward"]["preserved"])
            or not audit["slurs_matched"]
            or not audit.get("hidden_meters_matched", True)
            or not all(row.get("feature_markers", {}).values())):
            return False
    return True


def report_cases(results):
    fields = ("sha256", "converter", "convert_exit", "convert_error_kind", "probe_exit", "feature_markers",
              "probe_rejections", "audit", "forward", "source_sha256")
    return [{"fixture": Path(row["input"]).name, "check_passed": checks_pass([row]), **{k: row[k] for k in fields if k in row}}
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
    parser.add_argument("--artifacts", type=Path, help="Retain converted LilyPond sources by input hash and converter")
    parser.add_argument("--report", type=Path, help="Replace a sanitized, provenance-bearing summary")
    parser.add_argument("--reference", type=Path, help="Shared MusicXML reference for all explicit inputs")
    parser.add_argument("--playback-fixture", type=Path, help="Check source, layout, playback and staff selection")
    parser.add_argument("--reference-score", type=Path, help="Compare exact MIDI notes to this LilyPond score")
    parser.add_argument("--converter", choices=("ossia", "lilypond"), help="Limit explicit inputs to one converter")
    parser.add_argument("--reference-bars", type=int, help="Verified common prefix length in measures")
    parser.add_argument("--allow-shared-unit", action="store_true",
                        help="Use a single unambiguous divisions value for missing OMR units")
    parser.add_argument("--check", action="store_true", help="Fail if measured events or required feature markers do not match")
    parser.add_argument("--only-inputs", action="store_true", help="Use only the explicitly supplied inputs")
    parser.add_argument("inputs", nargs="*", type=Path, help="Additional MusicXML files")
    args = parser.parse_args()
    if (args.reference or args.playback_fixture or args.converter) and (not args.only_inputs or args.report):
        parser.error("reference, selection and converter options require --only-inputs and no --report")
    if args.reference_score and (not args.playback_fixture or args.reference_bars):
        parser.error("--reference-score requires --playback-fixture and full scores")
    if args.reference:
        if args.reference_bars is not None and args.reference_bars <= 0:
            parser.error("--reference-bars must be positive")
        from measure_timing import compare
    elif args.reference_bars is not None or args.allow_shared_unit:
        parser.error("--reference-bars and --allow-shared-unit require --reference")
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
    if args.playback_fixture:
        from selection import evaluate_selection, notes, render
        fixture = args.playback_fixture.resolve(strict=True)
        engine = args.lilypond_bin.resolve().parent
        fixture_hash = digest(fixture)
        reference_notes = None
        if args.reference_score:
            ref = render(fixture, engine, args.reference_score.resolve(strict=True))
            if ref.returncode:
                parser.error(ref.stderr.decode(errors="replace"))
            reference_notes = notes(ref.stdout)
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
            for method in ([args.converter] if args.converter else ("ossia", "lilypond")):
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
                if args.artifacts:
                    target = args.artifacts / row["sha256"] / f"{method}.ly"
                    target.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(generated, target)
                    row["source_sha256"] = digest(target)
                text = generated.read_text()
                (directory / "score.ly").write_text(text)
                (directory / "probe.ly").write_text('\\version "2.26.0"\n\\include "extract.ily"\n\\include "score.ly"\n')
                if args.playback_fixture:
                    row["fixture_sha256"] = fixture_hash
                    if args.reference_score:
                        row["reference_score_sha256"] = digest(args.reference_score)
                    try:
                        row["selection"] = evaluate_selection(fixture, engine, directory, reference_notes)
                    except (ValueError, KeyError, ET.ParseError, subprocess.SubprocessError) as error:
                        row["selection"] = {"passed": False, "error": str(error)}
                probe = run([str(lilypond), "-dno-print-pages", "probe.ly"], directory)
                row.update(probe_exit=probe.returncode, probe_log=probe.stderr.strip())
                if probe.returncode == 0 and (directory / "notation.jsonl").exists():
                    events = [json.loads(line) for line in (directory / "notation.jsonl").read_text().splitlines()]
                    row["probe_rejections"] = [event for event in events if event[0] == "reject"]
                    if args.reference:
                        row["reference_sha256"] = digest(args.reference)
                        try:
                            row["measure_timing"] = compare(
                                args.reference, directory / "input.musicxml", events,
                                source=text, count=args.reference_bars, allow_shared_unit=args.allow_shared_unit,
                            )
                        except (ValueError, KeyError, TypeError, IndexError, ZeroDivisionError, ET.ParseError) as error:
                            row["measure_timing_error"] = str(error)
                    if not row["probe_rejections"]:
                        try:
                            xml = ET.parse(directory / "input.musicxml").getroot()
                            row["feature_markers"] = feature_markers(xml, events, text)
                            forward = forward_audit(xml, events)
                            if forward is not None:
                                row["forward"] = forward
                            row["audit"] = evaluate(directory)
                        except (ValueError, KeyError, TypeError, IndexError, ZeroDivisionError, ET.ParseError) as error:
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
    if args.reference and any("measure_timing" not in row for row in results):
        sys.exit("Incomplete measure timing comparison. See converter and probe results.")
    if args.playback_fixture and any(not row.get("selection", {}).get("passed") for row in results):
        sys.exit("Measure index or selection check failed. See selection results.")
    if args.check and not passed:
        sys.exit(1)


if __name__ == "__main__":
    main()
