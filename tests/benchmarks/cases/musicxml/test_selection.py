import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/musicxml"))

from selection import check_grid, evaluate_selection, notes


class SelectionTest(unittest.TestCase):
    def test_requires_source_layout_playback_and_both_staves_in_order(self):
        xml = ET.fromstring("""<score-partwise><part>
            <measure number="0"><attributes><staves>2</staves></attributes></measure>
            <measure number="7"/>
        </part></score-partwise>""")
        columns = [[1, 1], [2, 2]]
        valid = dict(source_count=2, source_error=None, layout=columns, playback=columns,
                     staff_measures=[[1, 2], [1, 2]], intervals=6, clickable=6, issues=[])
        check_grid(xml, valid)
        self.assertTrue(valid["passed"])
        for mismatch in (dict(source_count=None), dict(source_error="unresolved"),
                         dict(layout=columns[::-1]), dict(playback=[[1, 2]]),
                         dict(staff_measures=[[1, 2]]), dict(staff_measures=[[1, 2], [2, 1]]),
                         dict(issues=[{"kind": "wrong-measure-source"}]), dict(clickable=5),
                         dict(intervals=0, clickable=0)):
            with self.subTest(mismatch=mismatch):
                row = {**valid, **mismatch}
                check_grid(xml, row)
                self.assertFalse(row["passed"])

    def test_rejects_inconsistent_part_or_staff_counts(self):
        for body in ("", "<part/>", "<part><measure/></part><part/>",
                     "<part><measure><attributes><staves>2</staves></attributes></measure>"
                     "<measure><attributes><staves>1</staves></attributes></measure></part>"):
            with self.assertRaises(ValueError):
                check_grid(ET.fromstring(f"<score-partwise>{body}</score-partwise>"), {})

    def test_midi_matches_exact_rationals_and_preserves_duplicate_notes(self):
        def bundle(status, *starts):
            data = [dict(pitch=60, start=dict(numerator=n, denominator=d),
                         duration=dict(numerator=1, denominator=4)) for n, d in starts]
            return json.dumps({"performance": {"status": status, "notes": data}})

        reference = notes(bundle("complete", (1, 3), (1, 3)))
        actual = notes(bundle("complete", (2, 6), (333, 1000)))
        self.assertEqual(sum(reference.values()), 2)
        self.assertEqual(sum((reference & actual).values()), 1)
        for data in (bundle("partial", (1, 3)), bundle("complete")):
            with self.assertRaises(ValueError):
                notes(data)

    @patch("selection.render")
    def test_keeps_render_failure_in_the_comparison(self, render):
        render.return_value = subprocess.CompletedProcess([], 1, stderr=b"invalid repeat")
        self.assertEqual(evaluate_selection(None, None, Path("."), None),
                         {"passed": False, "render_exit": 1, "error": "invalid repeat"})
