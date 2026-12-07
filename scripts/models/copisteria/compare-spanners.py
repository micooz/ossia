#!/usr/bin/env python3
"""Compare octave/pedal directions and written pitches per part and measure."""
from collections import Counter
from pathlib import Path
import sys
import xml.etree.ElementTree as ET


def read(path: str) -> tuple[Counter, Counter]:
    root = ET.parse(Path(path)).getroot()
    spans, pitches = Counter(), Counter()
    for part_index, part in enumerate(root.findall("part")):
        for measure_index, measure in enumerate(part.findall("measure")):
            for direction in measure.findall("direction"):
                for kind in ("octave-shift", "pedal"):
                    for item in direction.iter(kind):
                        spans[(part_index, measure_index, direction.findtext("staff", "1"),
                               kind, tuple(sorted(item.attrib.items())))] += 1
            for note in measure.findall("note"):
                if note.find("pitch") is not None:
                    pitches[(part_index, measure_index, note.findtext("staff", "1"),
                             note.findtext("pitch/step"), note.findtext("pitch/alter", "0"),
                             note.findtext("pitch/octave"))] += 1
    return spans, pitches


if len(sys.argv) != 3:
    raise SystemExit("usage: compare-spanners.py REFERENCE.musicxml ACTUAL.musicxml")
reference, actual = map(read, sys.argv[1:])
failed = False
for name, expected, observed in zip(("spanners", "pitches"), reference, actual):
    missing, extra = expected - observed, observed - expected
    print(f"{name}: expected={sum(expected.values())} actual={sum(observed.values())} "
          f"missing={sum(missing.values())} extra={sum(extra.values())}")
    if missing or extra:
        print(f"missing: {missing}\nextra: {extra}")
        failed = True
if failed:
    raise SystemExit(1)
