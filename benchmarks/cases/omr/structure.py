"""Compare page events without inferring voice mappings or musical alignment."""

from collections import Counter
from fractions import Fraction
import xml.etree.ElementTree as ET


def page(path, numbers=None, *, allow_shared_unit=False):
    root = ET.parse(path).getroot()
    if root.tag != "score-partwise":
        raise ValueError("expected partwise MusicXML")
    parts = root.findall("part")
    if not parts:
        raise ValueError("score has no parts")
    lists = [part.findall("measure") for part in parts]
    if numbers is not None:
        selected = []
        for measures in lists:
            by_number = {m.get("number"): m for m in measures}
            if len(by_number) != len(measures) or not all(n in by_number for n in numbers):
                raise ValueError("reference measure mapping is ambiguous")
            selected.append([by_number[n] for n in numbers])
        lists = selected
    counts = [len(measures) for measures in lists]
    if len(set(counts)) != 1 or not counts[0]:
        raise ValueError("parts have incompatible measure counts")
    events = [Counter() for _ in range(counts[0])]
    lengths = [[] for _ in events]
    shared = None
    if allow_shared_unit:
        units = {int(el.text) for el in root.findall("part/measure/attributes/divisions")}
        if len(units) == 1:
            shared = units.pop()
    inferred = []
    staff_counts, grace_notes = [], 0
    for measures in lists:
        divisions = None
        staves = 1
        for index, measure in enumerate(measures):
            cursor = high = Fraction(0)
            previous = None
            for element in measure:
                if element.tag == "attributes":
                    if element.findtext("divisions"):
                        divisions = int(element.findtext("divisions"))
                        if divisions <= 0:
                            raise ValueError("invalid divisions")
                    if element.findtext("staves"):
                        staves = max(staves, int(element.findtext("staves")))
                elif element.tag in ("note", "backup", "forward"):
                    if element.tag == "note" and element.find("grace") is not None:
                        grace_notes += 1
                        continue
                    duration = element.findtext("duration")
                    if divisions is None and shared is not None and shared > 0:
                        divisions = shared
                        inferred.append(len(staff_counts) + 1)
                    if divisions is None or duration is None:
                        raise ValueError("event duration is unavailable")
                    length = Fraction(int(duration), divisions)
                    if length < 0:
                        raise ValueError("negative event duration")
                    if element.tag == "backup":
                        cursor -= length
                        if cursor < 0:
                            raise ValueError("backup precedes measure")
                    elif element.tag == "forward":
                        cursor += length
                        high = max(high, cursor)
                    else:
                        chord = element.find("chord") is not None
                        if chord and previous is None:
                            raise ValueError("chord has no preceding note")
                        onset = previous if chord else cursor
                        if not chord:
                            previous = onset
                            cursor += length
                        high = max(high, onset + length)
                        staff = element.findtext("staff")
                        if staff is not None:
                            staves = max(staves, int(staff))
                        pitch = element.find("pitch")
                        if pitch is not None:
                            step, octave = pitch.findtext("step"), pitch.findtext("octave")
                            if step not in ("A", "B", "C", "D", "E", "F", "G") or octave is None:
                                raise ValueError("invalid pitch")
                            key = ("pitch", step, str(Fraction(pitch.findtext("alter", "0"))), int(octave))
                        elif element.find("rest") is not None:
                            key = ("rest",)
                        else:
                            raise ValueError("unsupported unpitched note")
                        events[index][(str(onset), key, str(length))] += 1
            lengths[index].append(str(high))
        staff_counts.append(staves)
    return {"events": events, "part_count": len(parts), "staff_counts": staff_counts,
            "lengths": lengths, "inferred_divisions_parts": inferred,
            "measure_count": counts[0], "grace_notes_excluded": grace_notes}


def totals(reference, output):
    matched = sum(sum((a & b).values()) for a, b in zip(reference, output))
    expected = sum(sum(x.values()) for x in reference)
    actual = sum(sum(x.values()) for x in output)
    return {"matched": matched, "reference": expected, "output": actual,
            "f1": 2 * matched / (expected + actual) if expected + actual else None}


def align_exact_measures(reference, output):
    """Locate unique identical measures; ambiguous or changed measures stay unscored."""
    ref_signatures = [frozenset(row.items()) for row in reference]
    out_signatures = [frozenset(row.items()) for row in output]
    ref_counts = Counter(ref_signatures)
    out_counts = Counter(out_signatures)
    matches = [(i, out_signatures.index(signature)) for i, signature in enumerate(ref_signatures)
               if signature and ref_counts[signature] == 1 and out_counts[signature] == 1]
    if any(a[1] >= b[1] for a, b in zip(matches, matches[1:])):
        return {"status": "ambiguous-order", "pairs": []}
    return {"status": "partial" if matches else "unavailable",
            "pairs": [[a + 1, b + 1] for a, b in matches],
            "reference_unaligned": len(reference) - len(matches),
            "output_unaligned": len(output) - len(matches)}


def compare(reference_path, output_path, numbers):
    try:
        reference = page(reference_path, numbers)
        output = page(output_path)
    except (ValueError, ET.ParseError, TypeError, ZeroDivisionError) as error:
        return {"status": "unavailable", "reason": str(error)}
    result = {"reference_part_count": reference["part_count"], "output_part_count": output["part_count"],
              "reference_staff_counts": reference["staff_counts"], "output_staff_counts": output["staff_counts"],
              "reference_measures": reference["measure_count"], "output_measures": output["measure_count"],
              "reference_grace_excluded": reference["grace_notes_excluded"],
              "output_grace_excluded": output["grace_notes_excluded"]}
    if reference["measure_count"] != output["measure_count"]:
        result["minimum_missing_measures"] = max(0, reference["measure_count"] - output["measure_count"])
        result["minimum_extra_measures"] = max(0, output["measure_count"] - reference["measure_count"])
        result["exact_measure_alignment"] = align_exact_measures(reference["events"], output["events"])
        return {"status": "incompatible-measures", **result}
    def counts(page_events, duration, kind):
        projected = []
        for measure in page_events:
            item = Counter()
            for event, count in measure.items():
                if event[1][0] == kind:
                    item[event if duration else event[:2]] += count
            projected.append(item)
        return projected
    result["pitch_onset"] = totals(counts(reference["events"], False, "pitch"), counts(output["events"], False, "pitch"))
    result["pitch_onset_duration"] = totals(counts(reference["events"], True, "pitch"), counts(output["events"], True, "pitch"))
    result["rests"] = totals(counts(reference["events"], True, "rest"), counts(output["events"], True, "rest"))
    return {"status": "ok", **result}
