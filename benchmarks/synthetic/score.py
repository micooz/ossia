"""Build original score events and render them to LilyPond and MusicXML."""

import random
import xml.etree.ElementTree as ET


UPPER = [("c'", "C", 4, 60), ("d'", "D", 4, 62), ("e'", "E", 4, 64),
         ("g'", "G", 4, 67), ("a'", "A", 4, 69), ("b'", "B", 4, 71), ("c''", "C", 5, 72)]
LOWER = [("c", "C", 3, 48), ("d", "D", 3, 50), ("e", "E", 3, 52),
         ("g", "G", 3, 55), ("a", "A", 3, 57), ("b", "B", 3, 59)]
PATTERNS = {3: ((4, 4, 4), (6, 2, 4), (2, 2, 4, 4), (8, 4)),
            4: ((4, 4, 4, 4), (6, 2, 4, 4), (2, 2, 4, 8), (8, 4, 2, 2))}
DURATIONS = {2: ("8", "eighth", False), 4: ("4", "quarter", False),
             6: ("4.", "quarter", True), 8: ("2", "half", False)}


def create(seed):
    rng = random.Random(seed)
    beats = 3 if seed % 2 else 4
    staves = 2 if seed % 3 == 0 else 1
    fifths = seed % 2
    events = []
    for staff in range(1, staves + 1):
        for measure in range(1, 5):
            cursor = 0
            for length in rng.choice(PATTERNS[beats]):
                rest = rng.random() < 0.13
                lily, step, octave, pitch = rng.choice(UPPER if staff == 1 else LOWER)
                events.append({"staff": staff, "measure": measure, "onset_ticks": cursor,
                               "duration_ticks": length, "rest": rest,
                               "lily": "r" if rest else lily, "step": None if rest else step,
                               "octave": None if rest else octave, "pitch": None if rest else pitch})
                cursor += length
    return {"divisions": 4, "beats": beats, "fifths": fifths, "staves": staves, "events": events}


def lilypond(score):
    staffs = []
    for staff in range(1, score["staves"] + 1):
        events = [e for e in score["events"] if e["staff"] == staff]
        music = " ".join(e["lily"] + DURATIONS[e["duration_ticks"]][0] for e in events)
        clef = "treble" if staff == 1 else "bass"
        key = "g" if score["fifths"] else "c"
        staffs.append(f"\\new Staff {{ \\clef {clef} \\key {key} \\major \\time {score['beats']}/4 {music} }}")
    return ('\\version "2.26.0"\n\\score { << ' + " ".join(staffs)
            + ' >> \\layout {} \\midi { \\tempo 4 = 120 } }\n')


def musicxml(score):
    root = ET.Element("score-partwise", version="4.0")
    part_list = ET.SubElement(root, "part-list")
    ET.SubElement(ET.SubElement(part_list, "score-part", id="P1"), "part-name").text = "Piano"
    part = ET.SubElement(root, "part", id="P1")
    for number in range(1, 5):
        measure = ET.SubElement(part, "measure", number=str(number))
        if number == 1:
            attrs = ET.SubElement(measure, "attributes")
            ET.SubElement(attrs, "divisions").text = "4"
            ET.SubElement(ET.SubElement(attrs, "key"), "fifths").text = str(score["fifths"])
            time = ET.SubElement(attrs, "time")
            ET.SubElement(time, "beats").text = str(score["beats"])
            ET.SubElement(time, "beat-type").text = "4"
            if score["staves"] > 1:
                ET.SubElement(attrs, "staves").text = str(score["staves"])
            for staff in range(1, score["staves"] + 1):
                clef = ET.SubElement(attrs, "clef", number=str(staff))
                ET.SubElement(clef, "sign").text = "G" if staff == 1 else "F"
                ET.SubElement(clef, "line").text = "2" if staff == 1 else "4"
        for staff in range(1, score["staves"] + 1):
            if staff > 1:
                ET.SubElement(ET.SubElement(measure, "backup"), "duration").text = str(score["beats"] * 4)
            for event in (e for e in score["events"] if e["staff"] == staff and e["measure"] == number):
                note = ET.SubElement(measure, "note")
                if event["rest"]:
                    ET.SubElement(note, "rest")
                else:
                    pitch = ET.SubElement(note, "pitch")
                    ET.SubElement(pitch, "step").text = event["step"]
                    ET.SubElement(pitch, "octave").text = str(event["octave"])
                ET.SubElement(note, "duration").text = str(event["duration_ticks"])
                ET.SubElement(note, "voice").text = str(staff)
                _, kind, dotted = DURATIONS[event["duration_ticks"]]
                ET.SubElement(note, "type").text = kind
                if dotted:
                    ET.SubElement(note, "dot")
                if score["staves"] > 1:
                    ET.SubElement(note, "staff").text = str(staff)
    return root
