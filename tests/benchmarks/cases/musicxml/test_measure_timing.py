import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/musicxml"))
from measure_timing import compare


def grid(time, position=0, length=4):
    return ["grid", 1, [[time, 4], [0, 1]], [], [[position, 4], [length, 4], length, 4]]


def note(time, step=0):
    return ["note", 2, [[time, 4], [0, 1]], [1, 1], [[step, 4, [0, 1]], [[1, 4]]]]


def end(time):
    return ["end", 1, [[time, 4], [0, 1]], [], []]


def score(length=4, step="D", unit="<divisions>1</divisions>"):
    return f"""<score-partwise><part id="a">
      <measure number="0"><attributes>{unit}</attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note></measure>
      <measure number="1"><forward><duration>{length}</duration></forward></measure>
      <measure number="2"><note><pitch><step>{step}</step><octave>4</octave></pitch><duration>1</duration></note>
      <forward><duration>3</duration></forward></measure></part></score-partwise>"""


class MeasureTimingTest(unittest.TestCase):
    def check_score(self, original, recognized, events, **options):
        with tempfile.TemporaryDirectory() as tmp:
            ref, xml = Path(tmp) / "ref.xml", Path(tmp) / "omr.xml"
            ref.write_text(original)
            xml.write_text(recognized)
            return compare(ref, xml, events, **options)

    def test_pickup_and_length_error_do_not_shift_local_note_scores(self):
        events = [grid(0, -1), note(0), grid(1, length=6), grid(7), note(7, 1), end(11)]
        result = self.check_score(score(), score(6), events)
        self.assertEqual(result["rendered"]["duration"]["matched"], 2)
        self.assertEqual(result["rendered"]["absolute"]["matched"], 1)
        self.assertEqual(result["bars"][2]["start_error"], "2")
        self.assertEqual(result["bars"][1]["length_error"], "2")
        self.assertEqual(result["bars"][0]["length_error"], "0")

    def test_multisets_separate_omr_and_conversion_errors(self):
        events = [grid(0, -1), note(0), note(0), grid(5), note(5, 1), end(9)]
        result = self.check_score(score(), score(step="E"), events)
        self.assertEqual(result["recognized"]["duration"]["matched"], 1)
        self.assertEqual(result["rendered"]["duration"]["matched"], 2)
        self.assertEqual(result["rendered"]["duration"]["output"], 3)
        self.assertEqual(result["preserved"]["duration"]["matched"], 1)
        self.assertEqual(result["bars"][2]["gained"], 1)

    def test_lost_notes_and_missing_bars_count_against_output(self):
        result = self.check_score(score(), score(), [grid(0, -1), note(0), end(5)])
        self.assertEqual(result["bars"][2]["lost"], 1)
        self.assertIsNone(result["bars"][2]["start_error"])
        self.assertEqual(result["rendered"]["duration"]["reference"], 2)

    def test_refuse_ambiguous_grid_or_unacknowledged_prefix(self):
        with self.assertRaises(ValueError):
            self.check_score(score(), score(), [note(0), end(4)])
        extra = score().replace("</part>", '<measure number="3"/></part>')
        with self.assertRaises(ValueError):
            self.check_score(score(), extra, [grid(0), end(4)])
        result = self.check_score(score(), extra, [grid(0), end(4)], count=3)
        self.assertEqual(result["counts"]["recognized"], 4)

    def test_missing_unit_requires_opt_in_and_reports_affected_part(self):
        part = score(unit="").split("<score-partwise>")[1].split("</score-partwise>")[0]
        raw = score().replace("</score-partwise>", part.replace('id="a"', 'id="b"') + "</score-partwise>")
        events = [grid(0, -1), note(0), grid(5), note(5, 1), end(9)]
        with self.assertRaisesRegex(ValueError, "duration is unavailable"):
            self.check_score(score(), raw, events)
        result = self.check_score(score(), raw, events, allow_shared_unit=True)
        self.assertEqual(result["inferred_divisions_parts"], [2])
        self.assertEqual(result["recognized"]["duration"]["output"], 4)
        mixed = raw.replace('<measure number="2">', '<measure number="2"><attributes>'
                            '<divisions>2</divisions></attributes>', 1)
        with self.assertRaisesRegex(ValueError, "duration is unavailable"):
            self.check_score(score(), mixed, events, allow_shared_unit=True)

    def test_hidden_slur_carrier_and_transient_meter_changes(self):
        helper = note(0)
        helper[3] = [2, 1]
        events = [grid(0, -1), note(0), helper, grid(1), grid(3, 2), grid(5), note(5, 1), end(9)]
        result = self.check_score(score(), score(), events,
                                  source='music\n' + r'\remove "Note_performer" \hideNotes')
        self.assertEqual(result["excluded_helper_notes"], 1)
        self.assertEqual(result["counts"]["rendered"], 3)
        self.assertEqual(result["preserved"]["duration"]["f1"], 1)

    def test_ambiguous_reference_or_unsupported_probe_cannot_pass(self):
        second = score(3).removeprefix("<score-partwise>").removesuffix("</score-partwise>")
        ref = score().replace("</score-partwise>", second + "</score-partwise>")
        with self.assertRaisesRegex(ValueError, "ambiguous reference"):
            self.check_score(ref, score(), [grid(0), end(9)])
        with self.assertRaisesRegex(ValueError, "supported metered score"):
            self.check_score(score(), score(), [grid(0), ["reject"], end(9)])
        with self.assertRaisesRegex(ValueError, "supported metered score"):
            self.check_score(score(), score(), [grid(0), ["unsupported", 1, [], [], "independent staff meters"], end(9)])
