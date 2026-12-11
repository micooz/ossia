#!/usr/bin/env python3
"""Check the actual LilyPond MIDI timing and velocity of the expression fixture."""

import argparse
import subprocess
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
FIXTURE = ROOT / "tests/fixtures/musicxml-conversion/pedal-offset.musicxml"


def events(path):
    data = path.read_bytes()
    assert data[:4] == b"MThd"
    division = int.from_bytes(data[12:14], "big")
    assert not division & 0x8000
    position = 14
    result = []

    def variable():
        nonlocal position
        number = 0
        while True:
            byte = data[position]
            position += 1
            number = (number << 7) | (byte & 0x7f)
            if byte < 128:
                return number

    while position < len(data):
        assert data[position:position + 4] == b"MTrk"
        end = position + 8 + int.from_bytes(data[position + 4:position + 8], "big")
        position += 8
        tick = 0
        status = 0
        while position < end:
            tick += variable()
            if data[position] & 0x80:
                status = data[position]
                position += 1
            if status == 0xff:
                position += 1
                size = variable()
                position += size
            elif status in (0xf0, 0xf7):
                size = variable()
                position += size
            else:
                size = 1 if status & 0xf0 in (0xc0, 0xd0) else 2
                value = data[position:position + size]
                position += size
                result.append((tick / division, status & 0xf0, tuple(value)))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--desktop", type=Path, required=True)
    parser.add_argument("--lilypond-bin", type=Path, required=True)
    args = parser.parse_args()
    desktop = args.desktop.resolve(strict=True)
    lily = (args.lilypond_bin / "lilypond").resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="ossia-xml-playback-") as temp:
        folder = Path(temp)
        readings = []
        for dynamic in ("p", "ffff", "change"):
            xml = FIXTURE.read_text().replace("<dynamics><p/></dynamics>", f"<dynamics><{'p' if dynamic == 'change' else dynamic}/></dynamics>")
            if dynamic == "change":
                xml = xml.replace('<note><pitch><step>A', '<direction><direction-type><pedal type="change" line="yes"/></direction-type></direction><note><pitch><step>A', 1)
            (folder / "input.musicxml").write_text(xml)
            subprocess.run([desktop, "__musicxml_worker"], cwd=folder, check=True, capture_output=True)
            source = (folder / "converted.ly").read_text()
            assert "\\repeat volta 2" in source
            assert source.index("g' 4") < source.index("\\staccato") < source.index("( ") < source.index("a' 4") < source.index(") ")
            assert "\n  }\n\\paper" in source
            source = source.replace("\n  }\n\\paper", "\n  \\midi { }\n  }\n\\paper", 1)
            (folder / "score.ly").write_text(source)
            engraving = subprocess.run([lily, "-dno-print-pages", "score.ly"], cwd=folder, check=True, capture_output=True, text=True)
            assert "unterminated" not in engraving.stderr.lower(), engraving.stderr
            result = events(folder / "score.midi")
            pedal = [(time, value[1]) for time, kind, value in result if kind == 0xb0 and value[0] == 64]
            expected_pedal = [(0.5, 127), (1.0, 0), (1.0, 127), (1.5, 0)] if dynamic == "change" else [(0.5, 127), (1.5, 0)]
            assert pedal == expected_pedal, pedal
            notes = [(time, value[0], value[1]) for time, kind, value in result if kind == 0x90 and value[1] > 0]
            assert len(notes) == 2 and notes[0][:2] == (0.0, 67) and notes[1][:2] == (1.0, 69), notes
            endings = [(time, value[0]) for time, kind, value in result if (kind == 0x80 or kind == 0x90 and value[1] == 0)]
            assert (0.5, 67) in endings, endings
            if dynamic != "change":
                readings.append(notes[0][2])
            if dynamic == "p":
                unfolded = source.replace("\\score  {", "\\score  { \\unfoldRepeats", 1)
                assert unfolded != source
                (folder / "score.ly").write_text(unfolded)
                subprocess.run([lily, "-dno-print-pages", "score.ly"], cwd=folder, check=True, capture_output=True)
                repeated = events(folder / "score.midi")
                attacks = [(time, value[0]) for time, kind, value in repeated if kind == 0x90 and value[1] > 0]
                assert attacks == [(0.0, 67), (1.0, 69), (4.0, 67), (5.0, 69)], attacks
                pedal = [(time, value[1]) for time, kind, value in repeated if kind == 0xb0 and value[0] == 64]
                assert pedal == [(0.5, 127), (1.5, 0), (4.5, 127), (5.5, 0)], pedal
        assert readings[0] < readings[1], readings
        print(f"pedal offsets, note onsets and unfolded repeat match; piano/fortissimo velocities: {readings}")


if __name__ == "__main__":
    main()
