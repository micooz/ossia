"""Score page-aligned MusicXML pitches and written note durations."""

import importlib.util
import json
from fractions import Fraction
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location("pitch_compare", ROOT / "benchmarks/cases/omr/copisteria/compare-reference.py")
pitch_compare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pitch_compare)


def page_numbers(annotation, mei_path):
    page = next(item for item in json.loads(annotation.read_text()) if item.get("id") == "p1")
    ids = page["target"]["resource"]["selector"]["value"]
    mei = ET.parse(mei_path).getroot()
    measures = {m.get("{http://www.w3.org/XML/1998/namespace}id"): m.get("n")
                for m in mei.iter("{http://www.music-encoding.org/ns/mei}measure")}
    numbers = [measures.get(i) for i in ids]
    if not numbers or any(n is None for n in numbers) or len(set(numbers)) != len(numbers):
        raise ValueError("page annotation does not identify unique numbered measures")
    return numbers


def written_parts(root):
    parts = []
    for part in root.findall("part"):
        divisions = None
        measures = []
        for measure in part.findall("measure"):
            entries = []
            for item in measure:
                if item.tag == "attributes" and item.findtext("divisions"):
                    divisions = int(item.findtext("divisions"))
                if item.tag != "note" or item.find("pitch") is None:
                    continue
                pitch = item.find("pitch")
                duration = item.findtext("duration")
                length = str(Fraction(int(duration), divisions)) if duration and divisions else None
                entries.append(((pitch.findtext("step"), pitch.findtext("alter", "0"), pitch.findtext("octave")), length))
            measures.append((measure.get("number"), entries))
        if any(entries for _, entries in measures):
            parts.append(measures)
    return parts


def score(reference_path, output_path, numbers):
    reference = ET.parse(reference_path).getroot()
    output = ET.parse(output_path).getroot()
    result = pitch_compare.compare(reference, output, numbers)
    refs, outs = written_parts(reference), written_parts(output)
    refs = [part for part in refs if any(dict(part).get(number) for number in numbers)]
    result["reference_part_measure_counts"] = [len(numbers) for part in refs]
    result["output_part_measure_counts"] = [len(part) for part in outs]
    if result["status"] != "ok":
        return result
    if len(refs) != len(outs):
        return {"status": "incompatible part or measure count"}
    matched = total_ref = total_out = unknown_ref = unknown_out = 0
    for ref_part, out_part in zip(refs, outs):
        by_number = dict(ref_part)
        for number, (_, actual) in zip(numbers, out_part):
            expected = by_number[number]
            unknown_ref += sum(length is None for _, length in expected)
            unknown_out += sum(length is None for _, length in actual)
            expected = [event for event in expected if event[1] is not None]
            actual = [event for event in actual if event[1] is not None]
            matched += pitch_compare.lcs(expected, actual)
            total_ref += len(expected)
            total_out += len(actual)
    result["written_pitch_duration"] = {
        "matched": matched, "reference": total_ref, "output": total_out,
        "f1": 2 * matched / (total_ref + total_out) if total_ref + total_out else None,
        "unknown_reference_durations": unknown_ref, "unknown_output_durations": unknown_out,
    }
    return result
