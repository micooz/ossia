"""Original short scores. Units are twelfths of a quarter, including exact triplets."""

import random
import xml.etree.ElementTree as ET

GROUPS = ("melody", "meter", "syncopation", "piano", "expression", "ensemble", "kit", "form")
# Numerator, denominator, alternative complete bars. The fourth arrangement is reserved.
RHYTHMS = {
    (2, 4): [(12, 6, 6), (6, 12, 6), (6, 6, 6, 6), (3, 3, 6, 12)],
    (3, 4): [(12, 12, 12), (6, 6, 12, 12), (18, 6, 12), (12, 6, 12, 6)],
    (4, 4): [(12, 6, 6, 12, 12), (6, 12, 6, 18, 6), (12, 12, 6, 6, 12), (6, 6, 6, 12, 6, 12)],
    (6, 8): [(18, 6, 6, 6), (12, 6, 12, 6), (6, 6, 6, 18), (6, 12, 6, 6, 6)],
    (12, 8): [(18, 18, 12, 6, 18), (12, 6, 18, 18, 18), (18, 12, 6, 18, 18), (6, 6, 6, 18, 6, 12, 18)],
}
LENGTH = {
    3: ("16", "16th"),
    4: ("8", "eighth"),
    6: ("8", "eighth"),
    12: ("4", "quarter"),
    18: ("4.", "quarter"),
    24: ("2", "half"),
}
DRUM = {36: "bd", 38: "sn", 42: "hh", 45: "toml", 49: "cymc"}
PROGRAM = {"piano": 0, "guitar": 24, "violin": 40, "drums": 0}


def create(group, variant, seed):
    rng = random.Random(seed)
    parts = {
        "piano": ["piano", "piano"],
        "ensemble": [
            ["piano", "violin"],
            ["guitar", "violin"],
            ["piano", "guitar"],
            ["guitar", "violin", "piano"],
        ][variant],
        "kit": [["drums"], ["guitar", "drums"], ["piano", "drums"], ["violin", "drums"]][variant],
    }.get(group, ["piano"])
    meter = [(2, 4), (3, 4), (6, 8), (12, 8)][variant] if group == "meter" else (4, 4)
    bars = [meter] * (12 if group == "form" else 6 + variant)
    if group == "form":
        bars[6:] = [(3, 4)] * 6
    pickup = group == "meter" and variant == 0
    if pickup:
        bars.insert(0, meter)
    events = []
    for part, instrument in enumerate(parts):
        origin = 0
        degree = rng.randint(0, 4)
        for m, sig in enumerate(bars):
            pattern = RHYTHMS[sig][3 if variant == 3 and m % 2 == 0 else rng.randrange(3)]
            if pickup and not m:
                pattern = [6]
            if group == "syncopation":
                pattern = [
                    [4, 4, 4, 6, 12, 6, 12],
                    [6, 12, 6, 12, 12],
                    [12, 4, 4, 4, 18, 6],
                    [6, 6, 4, 4, 4, 6, 12, 6],
                ][variant]
            if instrument == "drums":
                pattern = [6] * 8
            if group == "piano" and part:
                pattern = [24, 24] if variant == 0 else [6] * 8
            pos = 0
            for i, d in enumerate(pattern):
                degree = (degree + rng.choice([-2, -1, 1, 2])) % 7
                base = (
                    48
                    if instrument == "guitar" or (group == "piano" and part)
                    else 72
                    if instrument == "violin"
                    else 60
                )
                if group == "piano" and variant == 2 and m in (2, 3):
                    base = 48 if not part else 60
                keys = [base + [0, 2, 4, 5, 7, 9, 11][degree]]
                if group == "piano" and not part and i == 0:
                    keys += [base + 12, base + 16]
                if group == "melody" and i == 1 and m % 2 == 0:
                    keys = []
                if instrument == "drums":
                    keys = [
                        [36, 42, 38, 42, 36, 42, 38, 45][i]
                        if m % 2 == 0
                        else [49, 36, 38, 42, 45, 36, 38, 42][i]
                    ]
                tie = ""
                if group == "syncopation" and (m == 1 and i == len(pattern) - 1 or m == 2 and i == 0):
                    tie = "start" if m == 1 else "stop"
                    keys = [67]
                events.append(dict(part=part, bar=m, start=origin + pos, duration=d, pitches=keys, tie=tie))
                pos += d
            assert pos == (6 if pickup and not m else sig[0] * 48 // sig[1])
            origin += pos
    return dict(
        group=group,
        variant=variant,
        parts=parts,
        bars=bars,
        events=events,
        fifths=[0, 1, -1, 2][variant],
        length=origin,
        pickup=pickup,
    )


def pitch_name(p):
    return "C D EF G A B"[p % 12], p // 12 - 1


def lily_pitch(p):
    step, octave = pitch_name(p)
    return step.lower() + "'" * (octave - 3)


def notation(score):
    """Write two independent serializations of the same notated events."""
    xml = ET.Element("score-partwise", version="4.0")
    listing = ET.SubElement(xml, "part-list")
    lines = [r'\version "2.26.0"', r"\paper { tagline = ##f }", r"\score { <<"]
    for index, instrument in enumerate(score["parts"]):
        drum = instrument == "drums"
        ident = f"P{index + 1}"
        item = ET.SubElement(listing, "score-part", id=ident)
        ET.SubElement(item, "part-name").text = instrument
        body = ET.SubElement(xml, "part", id=ident)
        bass = instrument == "guitar" or (score["group"] == "piano" and index)
        lines.append(
            r"\new DrumStaff \drummode {" if drum else r"\new Staff { \clef " + ("bass" if bass else "treble")
        )
        for m, (n, den) in enumerate(score["bars"]):
            bar = ET.SubElement(body, "measure", number=str(m + 1))
            if not m or score["bars"][m] != score["bars"][m - 1]:
                fifths = score["fifths"] if not m else -1
                key = {-1: "f", 0: "c", 1: "g", 2: "d"}[fifths]
                lines.append(f"\\time {n}/{den} " + ("" if drum else f"\\key {key} \\major "))
                lines.append(r"\tempo 4 = " + ("120" if not m else "90"))
                attr = ET.SubElement(bar, "attributes")
                ET.SubElement(attr, "divisions").text = "12"
                ET.SubElement(ET.SubElement(attr, "key"), "fifths").text = str(fifths)
                time = ET.SubElement(attr, "time")
                ET.SubElement(time, "beats").text = str(n)
                ET.SubElement(time, "beat-type").text = str(den)
                clef = ET.SubElement(attr, "clef")
                ET.SubElement(clef, "sign").text = "percussion" if drum else "F" if bass else "G"
                ET.SubElement(clef, "line").text = "4" if bass else "2"
                if score["pickup"]:
                    lines.append(r"\partial 8")
                    bar.set("implicit", "yes")
            notes = [e for e in score["events"] if e["part"] == index and e["bar"] == m]
            triplets = 0
            for i, e in enumerate(notes):
                length, kind = LENGTH[e["duration"]]
                if e["duration"] == 4 and not triplets:
                    lines.append(r"\tuplet 3/2 {")
                    triplets = 3
                pitches = [DRUM[p] if drum else lily_pitch(p) for p in e["pitches"]]
                token = (
                    "<" + " ".join(pitches) + ">" if len(pitches) > 1 else pitches[0] if pitches else "r"
                ) + length
                if e["tie"] == "start":
                    token += "~"
                expression = score["group"] == "expression"
                if expression:
                    if not i:
                        dyn = "p" if m % 2 else "f"
                        token += "\\" + dyn + "("
                        direction = ET.SubElement(ET.SubElement(bar, "direction"), "direction-type")
                        ET.SubElement(ET.SubElement(direction, "dynamics"), dyn)
                    if i == len(notes) - 1:
                        token += ")"
                    if i == 1:
                        token += "-."
                lines.append(token)
                for j, p in enumerate(e["pitches"] or [None]):
                    note = ET.SubElement(bar, "note")
                    if j:
                        ET.SubElement(note, "chord")
                    if p is None:
                        ET.SubElement(note, "rest")
                    elif drum:
                        ET.SubElement(note, "unpitched")
                    else:
                        pitch = ET.SubElement(note, "pitch")
                        step, octave = pitch_name(p)
                        ET.SubElement(pitch, "step").text = step
                        ET.SubElement(pitch, "octave").text = str(octave)
                    ET.SubElement(note, "duration").text = str(e["duration"])
                    if e["tie"]:
                        ET.SubElement(note, "tie", type=e["tie"])
                    ET.SubElement(note, "type").text = kind
                    if length.endswith("."):
                        ET.SubElement(note, "dot")
                    if triplets:
                        mod = ET.SubElement(note, "time-modification")
                        ET.SubElement(mod, "actual-notes").text = "3"
                        ET.SubElement(mod, "normal-notes").text = "2"
                    if expression:
                        symbols = ET.SubElement(note, "notations")
                        if i in (0, len(notes) - 1):
                            ET.SubElement(symbols, "slur", type="stop" if i else "start")
                        if i == 1:
                            ET.SubElement(ET.SubElement(symbols, "articulations"), "staccato")
                if triplets:
                    triplets -= 1
                    if not triplets:
                        lines.append("}")
            lines.append("|")
            if score["group"] == "form" and m == 5:
                lines.append(r"\pageBreak")
        lines.append("}")
    lines.append(r">> \layout {} \midi {} }")
    return "\n".join(lines), ET.ElementTree(xml)


def attacks(score):
    rows = []
    for event in score["events"]:
        for key in event["pitches"]:
            if event["tie"] == "stop":
                assert rows[-1][2] == key
                rows[-1][1] += event["duration"]
            else:
                rows.append([event["start"], event["duration"], key, event["part"]])
    return sorted(rows)
