#!/usr/bin/env python3
"""Compare ordered pitches on one annotated CollabScore page."""

import argparse
import json
from pathlib import Path
import xml.etree.ElementTree as ET


def notes(measure):
    result = []
    for note in measure.findall("note"):
        pitch = note.find("pitch")
        if pitch is not None:
            result.append((pitch.findtext("step"), pitch.findtext("alter", "0"), pitch.findtext("octave")))
    return result


def lcs(left, right):
    row = [0] * (len(right) + 1)
    for a in left:
        old = row[:]
        for j, b in enumerate(right, 1):
            row[j] = old[j - 1] + 1 if a == b else max(old[j], row[j - 1])
    return row[-1]


def compare(reference, result, numbers):
    ref_parts = []
    for part in reference.findall("part"):
        by_number = {m.get("number"): notes(m) for m in part.findall("measure")}
        if not all(n in by_number for n in numbers):
            raise ValueError("reference has no matching measure numbers")
        part_notes = [by_number[n] for n in numbers]
        if any(part_notes):
            ref_parts.append(part_notes)
    result_parts = [[notes(m) for m in p.findall("measure")] for p in result.findall("part")]
    result_parts = [p for p in result_parts if any(p)]
    if len(ref_parts) != len(result_parts) or any(len(p) != len(numbers) for p in result_parts):
        return {"status": "incompatible part or measure count"}
    matched = expected = actual = 0
    for rp, op in zip(ref_parts, result_parts):
        for r, o in zip(rp, op):
            matched += lcs(r, o)
            expected += len(r)
            actual += len(o)
    return {"status": "ok", "matched": matched, "reference_pitches": expected, "output_pitches": actual,
            "ordered_pitch_f1": 2 * matched / (expected + actual) if expected + actual else None}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("annotation", type=Path)
    parser.add_argument("mei", type=Path)
    parser.add_argument("reference", type=Path)
    parser.add_argument("outputs", nargs="+", type=Path)
    args = parser.parse_args()
    page = next(a for a in json.loads(args.annotation.read_text()) if a.get("id") == "p1")
    ids = page["target"]["resource"]["selector"]["value"]
    mei = ET.parse(args.mei).getroot()
    ns = "{http://www.music-encoding.org/ns/mei}"
    id_attr = "{http://www.w3.org/XML/1998/namespace}id"
    measures = {m.get(id_attr): m.get("n") for m in mei.iter(ns + "measure")}
    numbers = [measures[i] for i in ids]
    if any(n is None for n in numbers) or len(set(numbers)) != len(numbers):
        raise ValueError("page IDs do not identify unique numbered MEI measures")
    reference = ET.parse(args.reference).getroot()
    result = {"reference_measure_numbers": numbers, "outputs": {}}
    for path in args.outputs:
        result["outputs"][str(path)] = compare(reference, ET.parse(path).getroot(), numbers)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
