from pathlib import Path
import sys
import unittest
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/musicxml"))

from check_staccato import Bar, audit, expected_notes, import_score, segmented_score


class StaccatoTest(unittest.TestCase):
    def test_matrix_covers_all_distinct_attachments_and_voice_combinations(self):
        source, bars = segmented_score()
        self.assertEqual(len(bars), 384)
        self.assertEqual(len({b.mark for b in bars}), 6)
        lines = source.splitlines()
        self.assertEqual(len({(lines[b.line - 1], lines[b.line]) for b in bars}), 384)
        self.assertEqual(sum(expected_notes(bars).values()), 672)
        xml, imported = import_score()
        self.assertEqual(len(imported), 12)
        self.assertEqual(len(ET.fromstring(xml).findall(".//staccato")), 12)
        self.assertEqual(sum(expected_notes(imported).values()), 18)

    def setUp(self):
        self.bar = Bar(False, (64, 67), mark=r"_\staccato", line=1)
        self.source = b"<e' g'>2_\\staccato"
        self.heads = [
            dict(kind="NoteHead", graphicId=str(pitch), hitOnly=False,
                 note=dict(pitch=pitch, numerator=0, denominator=1),
                 bbox=dict(y0=y, y1=y+1))
            for pitch, y in [(64, 4), (67, 2)]
        ]
        self.dot = dict(kind="Script", graphicId="dot", hitOnly=False, owners=["64", "67"],
                        span=dict(byteStart=8, byteEnd=len(self.source), start=dict(line=1)),
                        bbox=dict(y0=6, y1=7))

    def check(self, *dots):
        return audit([dict(objects=[*self.heads, *dots])], self.source, [self.bar])

    def test_requires_one_visible_dot_on_the_complete_chord(self):
        self.assertEqual(self.check(self.dot, dict(self.dot, hitOnly=True)), [])
        self.assertTrue(self.check())
        self.assertTrue(self.check(self.dot, self.dot))
        for owners in [[], ["other"], ["67"]]:
            with self.subTest(owners=owners):
                self.assertTrue(self.check(dict(self.dot, owners=owners)))

    def test_rejects_wrong_side_overlap_and_partial_or_misplaced_selection(self):
        for change in [dict(bbox=dict(y0=0, y1=1)), dict(bbox=dict(y0=4, y1=5)),
                       dict(span=None), dict(span=dict(self.dot["span"], byteStart=9)),
                       dict(span=dict(self.dot["span"], start=dict(line=2)))]:
            with self.subTest(change=change):
                self.assertTrue(self.check(dict(self.dot, **change)))


if __name__ == "__main__":
    unittest.main()
