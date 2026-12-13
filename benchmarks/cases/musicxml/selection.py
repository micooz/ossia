"""Check a full, uncompressed partwise score through the native playback fixture."""

from collections import Counter
from fractions import Fraction
import json
from pathlib import Path
import subprocess
import xml.etree.ElementTree as ET


def render(fixture, engine, score):
    return subprocess.run([fixture, engine, score, "--all"], capture_output=True, timeout=180)


def notes(bundle):
    performance = json.loads(bundle)["performance"]
    if performance["status"] != "complete" or not performance["notes"]:
        raise ValueError("expected complete, nonempty MIDI evidence")

    def quarter(time):
        return Fraction(time["numerator"], time["denominator"])

    return Counter((n["pitch"], quarter(n["start"]), quarter(n["duration"]))
                   for n in performance["notes"])


def check_grid(xml, result):
    """Require one ordered target per staff and measure, without geometry-only recovery."""
    parts = xml.findall("part")
    counts = {len(part.findall("measure")) for part in parts}
    if len(counts) != 1 or not all(counts):
        raise ValueError("expected equal, nonempty part lengths")
    count = counts.pop()
    staves = 0
    for part in parts:
        first = int(part.find("measure").findtext("attributes/staves", "1"))
        if first < 1 or any(int(s.text) != first for s in part.findall("measure/attributes/staves")):
            raise ValueError("expected a constant positive staff count per part")
        staves += first
    ordinal = list(range(1, count + 1))
    columns = [[i, i] for i in ordinal]
    result.update(expected_measures=count, expected_staves=staves)
    result["passed"] = (
        result["source_count"] == count and not result["source_error"]
        and result["layout"] == columns and result["playback"] == columns
        and result["staff_measures"] == [ordinal] * staves
        and result["intervals"] == result["clickable"] >= staves * count and not result["issues"]
    )


def evaluate_selection(fixture, engine, folder, reference):
    proc = render(fixture, engine, folder / "score.ly")
    if proc.returncode:
        return {"passed": False, "render_exit": proc.returncode, "error": proc.stderr.decode(errors="replace")}
    checked = subprocess.run(["node", Path(__file__).with_suffix(".mjs")], input=proc.stdout,
                             capture_output=True, timeout=60)
    if checked.returncode:
        return {"passed": False, "audit_exit": checked.returncode, "error": checked.stderr.decode(errors="replace")}
    result = json.loads(checked.stdout)
    check_grid(ET.parse(folder / "input.musicxml").getroot(), result)
    if reference is not None:
        actual = notes(proc.stdout)
        matched = sum((reference & actual).values())
        expected, total = sum(reference.values()), sum(actual.values())
        result["midi"] = {"matched": matched, "reference": expected, "output": total,
                          "f1": 2 * matched / (expected + total)}
    return result
