import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import tempfile
import unittest
from pathlib import Path

from score import score


def xml(notes, measures=1):
    body = "".join(f"<measure number='{i + 1}'><attributes><divisions>2</divisions></attributes>{notes}</measure>"
                   for i in range(measures))
    return f"<score-partwise><part id='p'>{body}</part></score-partwise>"


def note(step, duration):
    return f"<note><pitch><step>{step}</step><octave>4</octave></pitch><duration>{duration}</duration></note>"


class ScoreTest(unittest.TestCase):
    def test_separates_pitch_and_duration_and_rejects_missing_measure(self):
        with tempfile.TemporaryDirectory() as tmp:
            reference = Path(tmp) / "ref.xml"
            output = Path(tmp) / "out.xml"
            reference.write_text(xml(note("C", 2) + note("D", 2)))
            output.write_text(xml(note("C", 2) + note("D", 1)))
            result = score(reference, output, ["1"])
            self.assertEqual(result["ordered_pitch_f1"], 1.0)
            self.assertEqual(result["written_pitch_duration"]["f1"], 0.5)
            output.write_text(xml(note("C", 2), measures=2))
            self.assertEqual(score(reference, output, ["1"])["status"], "incompatible part or measure count")

    def test_ignores_reference_part_silent_on_selected_page(self):
        with tempfile.TemporaryDirectory() as tmp:
            reference = Path(tmp) / "ref.xml"
            output = Path(tmp) / "out.xml"
            reference.write_text("<score-partwise><part id='silent'><measure number='1'/><measure number='2'>"
                                 + note("D", 2) + "</measure></part><part id='active'><measure number='1'>"
                                 + "<attributes><divisions>2</divisions></attributes>" + note("C", 2)
                                 + "</measure></part></score-partwise>")
            output.write_text(xml(note("C", 2)))
            result = score(reference, output, ["1"])
            self.assertEqual(result["status"], "ok")
            self.assertEqual(result["written_pitch_duration"]["f1"], 1.0)


if __name__ == "__main__":
    unittest.main()
