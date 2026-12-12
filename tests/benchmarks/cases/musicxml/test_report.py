import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/musicxml"))

import unittest
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

from run import report_cases, checks_pass, write_report, forward_audit
from audit import evaluate, parse_xml, slur_pairs


class ReportTest(unittest.TestCase):
    def test_report_removes_local_paths_and_logs(self):
        row = {"input": "/private/user/score.musicxml", "sha256": "abc", "converter": "ossia",
               "convert_exit": 0, "convert_log": "/private/user/token", "probe_log": "details"}
        self.assertEqual(report_cases([row]), [{"fixture": "score.musicxml", "check_passed": False, "sha256": "abc",
                                               "converter": "ossia", "convert_exit": 0}])

    def test_missing_audit_fails_checks(self):
        self.assertFalse(checks_pass([{"convert_exit": 0, "probe_exit": 0}]))

    def test_forward_uses_input_units_and_same_gate_for_both_converters(self):
        xml = ET.fromstring("""<score-partwise><part><measure>
          <attributes><divisions>6</divisions></attributes><forward><duration>3</duration></forward>
        </measure></part></score-partwise>""")
        skip = ["skip", 3, [[0, 1], [0, 1]], [], [[[1, 8], 0, 0]]]
        end = ["end", 1, [[1, 8], [0, 1]], [], []]
        self.assertTrue(forward_audit(xml, [skip, end])["preserved"])
        xml.find(".//duration").text = "4"
        self.assertFalse(forward_audit(xml, [skip, end])["preserved"])
        xml.find(".//measure").remove(xml.find(".//attributes"))
        self.assertIsNone(forward_audit(xml, [skip, end])["expected"])
        self.assertTrue(forward_audit(xml, [skip, end])["preserved"])
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            ET.ElementTree(xml).write(path / "input.musicxml")
            (path / "notation.jsonl").write_text("")
            for converter in ("ossia", "lilypond"):
                row = {"converter": converter, "convert_exit": 0, "probe_exit": 0,
                       "audit": evaluate(path), "forward": forward_audit(xml, [])}
                self.assertFalse(checks_pass([row]))

    def test_slurs_compare_endpoints_independently_of_numbering(self):
        events = [(1, "start", 0), (2, "start", 1), (1, "stop", 2), (2, "stop", 3)]
        renamed = [(n + 5, action, t) for n, action, t in events]
        nested = events[:2] + [(2, "stop", 2), (1, "stop", 3)]
        self.assertEqual(slur_pairs(events), slur_pairs(renamed))
        self.assertNotEqual(slur_pairs(events), slur_pairs(nested))
        self.assertIsNone(slur_pairs(events[:-1]))

    def test_grace_slur_starts_at_the_following_beat(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "input.musicxml"
            path.write_text("""<score-partwise><part><measure>
              <note><rest/><duration>1</duration></note>
              <note><grace/><notations><slur type="start"/></notations></note>
              <note><duration>1</duration><notations><slur type="stop"/></notations></note>
            </measure></part></score-partwise>""")
            self.assertEqual(parse_xml(path)[3], {(1, 1): 1})

    def test_explicit_clef_still_requires_a_match_without_notes(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            (path / "input.musicxml").write_text("""<score-partwise><part><measure>
              <attributes><clef><sign>F</sign><line>4</line></clef></attributes>
            </measure></part></score-partwise>""")
            (path / "notation.jsonl").write_text('["clef",2,[[0,1],[0,1]],[],["clefs.G",-2,0]]')
            self.assertFalse(checks_pass([{"convert_exit": 0, "probe_exit": 0, "audit": evaluate(path)}]))

    def test_failed_serialization_preserves_existing_report(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "report.json"
            path.write_text("existing")
            with self.assertRaises(TypeError):
                write_report(path, {"bad": object()})
            self.assertEqual(path.read_text(), "existing")


if __name__ == "__main__":
    unittest.main()
