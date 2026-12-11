import tempfile
import unittest
from pathlib import Path

from structure import compare


def document(parts):
    return "<score-partwise>" + "".join(f"<part id='p{i}'>{body}</part>" for i, body in enumerate(parts)) + "</score-partwise>"


def measure(body):
    return f"<measure number='1'><attributes><divisions>2</divisions></attributes>{body}</measure>"


def note(step):
    return f"<note><pitch><step>{step}</step><octave>4</octave></pitch><duration>2</duration></note>"


class StructureTest(unittest.TestCase):
    def test_split_parts_preserve_events_and_report_staff_difference(self):
        with tempfile.TemporaryDirectory() as tmp:
            ref, out = Path(tmp) / "ref.xml", Path(tmp) / "out.xml"
            ref.write_text(document([measure(note("C") + "<backup><duration>2</duration></backup>" + note("E"))]))
            out.write_text(document([measure(note("C")), measure(note("E"))]))
            result = compare(ref, out, ["1"])
            self.assertEqual(result["status"], "ok")
            self.assertEqual(result["pitch_onset_duration"]["f1"], 1)
            self.assertEqual((result["reference_part_count"], result["output_part_count"]), (1, 2))

    def test_wrong_onset_is_not_hidden_and_extra_measure_is_not_skipped(self):
        with tempfile.TemporaryDirectory() as tmp:
            ref, out = Path(tmp) / "ref.xml", Path(tmp) / "out.xml"
            ref.write_text(document([measure(note("C"))]))
            out.write_text(document([measure("<forward><duration>2</duration></forward>" + note("C"))]))
            self.assertEqual(compare(ref, out, ["1"])["pitch_onset"]["f1"], 0)
            out.write_text(document([measure(note("C")) + "<measure number='2'/> "]))
            result = compare(ref, out, ["1"])
            self.assertEqual(result["status"], "incompatible-measures")
            self.assertEqual((result["reference_measures"], result["output_measures"]), (1, 2))
            self.assertEqual(result["minimum_extra_measures"], 1)


if __name__ == "__main__":
    unittest.main()
