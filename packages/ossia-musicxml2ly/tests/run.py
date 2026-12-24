#!/usr/bin/env python3
"""Run each pinned MusicXML input through both converters and the same engraver."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction
import json
from pathlib import Path
import re
import shlex
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
import zipfile

import midi_check


CORPUS_REV = "0618bdee1bfcb965ffdd9f4e52271c909d744fd1"
CASE_COUNT = 185
LILYPOND_VERSION = json.loads((Path(__file__).resolve().parents[3] / "vendor/ENGINE.lock").read_text())["version"]
BASELINE = Path(__file__).with_name("baseline.json")
ENGRAVING = ("conversion_failed", "render_failed", "rendered")
SEMANTICS = ("unavailable", "mismatch", "matched")
SUFFIXES = {".xml", ".musicxml", ".mxl"}
ENDING_CASE = "45b-RepeatWithAlternatives.musicxml"


def invoke(args, cwd, log):
    try:
        result = subprocess.run(
            args, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
            timeout=60, check=False,
        )
    except subprocess.TimeoutExpired as error:
        log.write_bytes(error.stdout or b"")
        raise RuntimeError(f"Timed out: {shlex.join(map(str, args))}; see {log}") from error
    log.write_bytes(result.stdout)
    if result.returncode < 0:
        raise RuntimeError(f"Subprocess ended by signal {-result.returncode}; see {log}")
    return result.returncode


def unpack(path, work):
    if path.suffix.lower() != ".mxl":
        return path
    with zipfile.ZipFile(path) as archive:
        root = ET.fromstring(archive.read("META-INF/container.xml"))
        rootfiles = [
            el.attrib["full-path"]
            for el in root.iter()
            if el.tag.rsplit("}", 1)[-1] == "rootfile"
        ]
        # The MusicXML container specification puts the MusicXML rootfile
        # first; later entries can correspond to other formats such as PDF.
        if not rootfiles:
            raise ValueError(f"{path}: MXL has no rootfile")
        output = work / "input.musicxml"
        output.write_bytes(archive.read(rootfiles[0]))
        return output


def semantics(lilypond, work, source, log, parser):
    try:
        midi_source = midi_check.midi_enabled(source.read_text(encoding="utf-8"))
    except ValueError as error:
        log.write_text(str(error) + "\n", encoding="utf-8")
        return "unavailable", str(error)
    score = work / "audition.ly"
    score.write_text(midi_source, encoding="utf-8")
    code = invoke([lilypond, "--svg", "-o", "audition", score], work, log)
    rendered = work / "audition.midi"
    if code or not rendered.is_file():
        return "unavailable", "engravable MIDI could not be generated"
    actual, tolerance = midi_check.from_midi(rendered, parser)
    difference = midi_check.first_difference(
        midi_check.from_musicxml(work / "input.musicxml"), actual, tolerance,
    )
    return ("matched", None) if difference is None else ("mismatch", difference)


def check_endings(lilypond, work, source, logs, parser):
    text = source.read_text(encoding="utf-8")
    # This fixture contains one two-ending repeat; both numbered volta blocks
    # must be present. MIDI is checked separately after explicit unfolding.
    structure = ("matched" if re.search(r"\\alternative\s*\{", text)
                 and re.search(r"\\volta\s+1\s*\{", text)
                 and re.search(r"\\volta\s+2\s*\{", text) else "mismatch")
    (logs / "endings-structure.log").write_text(
        f"two numbered volta blocks: {structure}\n", encoding="utf-8",
    )
    try:
        midi_source = midi_check.midi_enabled(text)
        midi_source, count = re.subn(
            r"(\\score\s*\{)", r"\1 \\unfoldRepeats", midi_source, count=1,
        )
        if count != 1:
            raise ValueError("cannot find score to unfold")
    except ValueError as error:
        (logs / "endings-midi.log").write_text(str(error) + "\n", encoding="utf-8")
        return structure, "unavailable"
    score = work / "endings.ly"
    score.write_text(midi_source, encoding="utf-8")
    code = invoke([lilypond, "-dno-print-pages", "-o", "endings", score], work, logs / "endings-midi.log")
    output = work / "endings.midi"
    if code or not output.is_file():
        return structure, "unavailable"
    actual, tolerance = midi_check.from_midi(output, parser)
    expected = [(72, Fraction(4 * i), Fraction(4)) for i in range(5)]
    difference = midi_check.first_difference(expected, actual, tolerance)
    if difference:
        with (logs / "endings-midi.log").open("a", encoding="utf-8") as log:
            log.write("\n" + difference + "\n")
    return structure, "mismatch" if difference else "matched"


def run_case(path, args, flavor, parser):
    logs = args.output / flavor / path.name
    logs.mkdir(parents=True, exist_ok=True)
    case = {"engraving": "conversion_failed", "warning_count": 0}
    with TemporaryDirectory(prefix="ossia-musicxml-") as temp:
        work = Path(temp)
        source = unpack(path, work)
        # Identical names and bytes for both converters, including the MXL.
        input_file = work / "input.musicxml"
        if source != input_file:
            input_file.write_bytes(source.read_bytes())
        output_file = work / "converted.ly"
        command = (
            [args.converter, input_file, output_file]
            if flavor == "rust" else
            [args.musicxml2ly, "-o", output_file, input_file]
        )
        convert_log = logs / "convert.log"
        code = invoke(command, work, convert_log)
        case["conversion_warnings"] = count_warnings(convert_log)
        case["warning_count"] = case["conversion_warnings"]
        if code == 0 and output_file.is_file() and output_file.stat().st_size:
            case["engraving"] = "render_failed"
            render_log = logs / "render.log"
            code = invoke([args.lilypond, "--svg", "-o", "score", output_file], work, render_log)
            case["render_warnings"] = count_warnings(render_log)
            case["warning_count"] += case["render_warnings"]
            if diagnostics := render_diagnostics(render_log):
                case["diagnostics"] = diagnostics
            if code == 0 and any(svg.stat().st_size for svg in work.glob("score*.svg")):
                case["engraving"] = "rendered"
        if path.name in midi_check.CASES:
            case["midi"] = "unavailable"
            if case["engraving"] == "rendered":
                case["midi"], details = semantics(
                    args.lilypond, work, output_file, logs / "midi.log", parser,
                )
                if details:
                    case["midi_detail"] = details
        if path.name == ENDING_CASE:
            case["endings"] = case["unfolded_midi"] = "unavailable"
            if case["engraving"] == "rendered":
                case["endings"], case["unfolded_midi"] = check_endings(
                    args.lilypond, work, output_file, logs, parser,
                )
    return case


def render_diagnostics(log):
    """Some lost events and internal errors still produce an SVG and exit zero."""
    text = log.read_bytes().lower()
    counts = {}
    for phrase in ("programming error:", "cannot find context", "discarding event", "conflict with event"):
        if count := text.count(phrase.encode()):
            counts[phrase.rstrip(":")] = count
    return counts


def count_warnings(log):
    return len(re.findall(rb"\bwarning:", log.read_bytes(), flags=re.IGNORECASE))


def check_version(binary, name):
    result = subprocess.run(
        [binary, "--version"], capture_output=True, text=True, timeout=15, check=True,
    )
    version = result.stdout.splitlines()[0]
    if not re.search(r"(?<![\d.])" + re.escape(LILYPOND_VERSION) + r"(?![\d.])", version):
        raise ValueError(f"{name}: expected {LILYPOND_VERSION}, got {version!r}")


def check_corpus(path):
    revision = subprocess.run(
        ["git", "-C", path, "rev-parse", "HEAD"],
        capture_output=True, text=True, check=True,
    ).stdout.strip()
    if revision != CORPUS_REV:
        raise ValueError(f"corpus: expected {CORPUS_REV}, got {revision}")
    changes = subprocess.run(
        ["git", "-C", path, "status", "--porcelain", "--", "xmlFiles"],
        capture_output=True, text=True, check=True,
    ).stdout
    if changes:
        raise ValueError("corpus xmlFiles has local changes")


def verify_baseline(results, baseline):
    if (baseline["corpus_revision"], baseline["lilypond_version"]) != (
        CORPUS_REV, LILYPOND_VERSION,
    ):
        raise ValueError("baseline corpus or LilyPond version differs from runner")
    regressions = []
    for flavor, cases in results.items():
        expected = baseline["results"][flavor]
        if set(cases) != set(expected):
            raise ValueError(f"{flavor}: corpus does not match the baseline manifest")
        for name, result in cases.items():
            for issue, count in result.get("diagnostics", {}).items():
                limit = expected[name].get("diagnostics", {}).get(issue, 0)
                if count > limit:
                    regressions.append(f"{flavor}/{name} {issue}: {limit} -> {count}")
            for key, states in (("engraving", ENGRAVING), ("midi", SEMANTICS),
                                ("endings", SEMANTICS), ("unfolded_midi", SEMANTICS)):
                before, after = expected[name].get(key), result.get(key)
                if before == after:
                    continue
                if before is None or after is None:
                    raise ValueError(f"{flavor}/{name}: {key} assertion set changed")
                regressed = states.index(after) < states.index(before)
                description = f"{flavor}/{name} {key}: {before} -> {after}"
                if regressed:
                    regressions.append(description)
                else:
                    print("Improved:", description)
    for regression in regressions:
        print("Regression:", regression)
    return int(bool(regressions))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--corpus", type=Path, default=Path(__file__).resolve().parent / "corpus",
        help="test-suite repository root (default: tests/corpus)",
    )
    parser.add_argument("--lilypond-root", type=Path, required=True)
    parser.add_argument("--converter", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True, help="new directory for report and logs")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--report-only", action="store_true", help="measure without gating")
    args = parser.parse_args()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=False)
    args.converter = args.converter.resolve(strict=True)
    args.corpus = args.corpus.resolve(strict=True)
    check_corpus(args.corpus)
    lilypond_root = args.lilypond_root.resolve(strict=True)
    args.lilypond = lilypond_root / "bin/lilypond"
    args.musicxml2ly = lilypond_root / "bin/musicxml2ly"
    check_version(args.lilypond, "lilypond")
    check_version(args.musicxml2ly, "musicxml2ly")
    midi_parser = midi_check.load_parser(
        lilypond_root / f"share/lilypond/{LILYPOND_VERSION}/python/midi.py"
    )
    files = sorted(
        path for path in (args.corpus / "xmlFiles").rglob("*")
        if path.is_file() and path.suffix.lower() in SUFFIXES
    )
    filenames = {path.name for path in files}
    if len(files) != CASE_COUNT or len(filenames) != CASE_COUNT:
        raise ValueError(f"expected {CASE_COUNT} inputs with distinct names; found {len(files)}")
    if not midi_check.CASES.issubset(filenames):
        raise ValueError("corpus is missing MIDI oracle inputs")
    results = {}
    for flavor in ("legacy", "rust"):
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            cases = pool.map(lambda path: run_case(path, args, flavor, midi_parser), files)
            results[flavor] = {path.name: case for path, case in zip(files, cases)}
        cases = results[flavor].values()
        converted = sum(case["engraving"] != "conversion_failed" for case in cases)
        rendered = sum(case["engraving"] == "rendered" for case in cases)
        conversion_warnings = sum(case["conversion_warnings"] > 0 for case in cases)
        render_warnings = sum(case.get("render_warnings", 0) > 0 for case in cases)
        issues = sum(sum(case.get("diagnostics", {}).values()) for case in cases)
        matched = sum(case.get("midi") == "matched" for case in cases)
        print(
            f"{flavor}: {converted}/{CASE_COUNT} convert; {rendered}/{CASE_COUNT} render; "
            f"{conversion_warnings} inputs with conversion warnings; "
            f"{render_warnings} inputs with engraving warnings; {issues} render diagnostics; "
            f"{matched}/{len(midi_check.CASES)} MIDI checks match",
            flush=True,
        )
    report = {
        "corpus_revision": CORPUS_REV, "lilypond_version": LILYPOND_VERSION, "results": results,
    }
    (args.output / "report.json").write_text(
        json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8",
    )
    import ending_order
    ending_order.check(args.converter, lilypond_root, args.corpus)
    import notation_cases
    notation_cases.check(args.converter, lilypond_root, args.corpus)
    return 0 if args.report_only else verify_baseline(
        results, json.loads(BASELINE.read_text(encoding="utf-8"))
    )


if __name__ == "__main__":
    raise SystemExit(main())
