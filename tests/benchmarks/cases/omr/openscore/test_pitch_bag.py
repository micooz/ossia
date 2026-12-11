import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[5] / "benchmarks/cases/omr/openscore"))

import tempfile
import unittest
from pathlib import Path

from pitch_bag import compare, pitches


class PitchBagTest(unittest.TestCase):
    def test_ignores_part_grouping_but_counts_duplicate_pitches(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            first = directory / "first.xml"
            second = directory / "second.xml"
            note = "<note><pitch><step>C</step><octave>4</octave></pitch></note>"
            first.write_text(f"<score-partwise><part><measure>{note}{note}</measure></part></score-partwise>")
            second.write_text(f"<score-partwise><part><measure>{note}</measure></part>"
                              f"<part><measure>{note}</measure></part></score-partwise>")
            self.assertEqual(compare(pitches(first), pitches(second))["f1"], 1)
            second.write_text(f"<score-partwise><part><measure>{note}</measure></part></score-partwise>")
            self.assertAlmostEqual(compare(pitches(first), pitches(second))["f1"], 2 / 3)

    def test_rejects_empty_reference(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "empty.xml"
            path.write_text("<score-partwise/>")
            with self.assertRaises(ValueError):
                pitches(path)


if __name__ == "__main__":
    unittest.main()
