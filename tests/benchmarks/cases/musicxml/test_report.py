import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/musicxml"))

import unittest
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

from run import report_cases, checks_pass, write_report, forward_audit, feature_markers
from audit import evaluate, parse_xml, slur_pairs, xml_hygiene, ly_hygiene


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

    def test_hidden_meter_visibility_gates_checks_pass(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            (path / "input.musicxml").write_text("""<score-partwise><part><measure>
              <attributes><divisions>1</divisions>
                <time print-object="no"><beats>5</beats><beat-type>4</beat-type></time>
              </attributes>
            </measure></part></score-partwise>""")
            (path / "notation.jsonl").write_text('["time-signature-visible",1,[[0,1],[0,1]],[],[true]]\n')
            audit = evaluate(path)
            self.assertEqual(audit["source_hidden_meters"], 1)
            self.assertFalse(audit["hidden_meters_matched"])
            self.assertFalse(checks_pass([{"convert_exit": 0, "probe_exit": 0, "audit": audit}]))
            (path / "notation.jsonl").write_text('["time-signature-visible",1,[[0,1],[0,1]],[],[false]]\n')
            audit = evaluate(path)
            self.assertTrue(audit["hidden_meters_matched"])
            self.assertTrue(checks_pass([{"convert_exit": 0, "probe_exit": 0, "audit": audit}]))

    def test_feature_markers_require_visible_dynamics_and_detect_ottava(self):
        xml = ET.fromstring("""<score-partwise><part><measure>
          <direction><direction-type><dynamics><f/></dynamics></direction-type></direction>
          <direction><direction-type><octave-shift type="down" size="8"/></direction-type></direction>
        </measure></part></score-partwise>""")
        hidden_only = [["dynamic", 1, [[0, 1], [0, 1]], [], ["f", False]]]
        self.assertEqual(feature_markers(xml, hidden_only, ""), {"dynamics": False, "ottava": False})
        visible_and_ottava = [
            ["dynamic", 1, [[0, 1], [0, 1]], [], ["f", True]],
            ["ottava", 1, [[0, 1], [0, 1]], [], [1]],
        ]
        self.assertEqual(feature_markers(xml, visible_and_ottava, ""), {"dynamics": True, "ottava": True})

    def test_xml_and_ly_hygiene_detect_structural_bloat_and_rest_positions(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            xml_path = path / "score.musicxml"
            xml_path.write_text("""<score-partwise><part><measure>
              <attributes><divisions>3</divisions><clef><sign>G</sign><line>2</line></clef></attributes>
              <note><pitch><step>C</step><octave>5</octave></pitch><duration>3</duration><voice>1</voice></note>
              <attributes><clef><sign>F</sign><line>4</line></clef></attributes>
              <note><pitch><step>C</step><octave>3</octave></pitch><duration>3</duration><voice>1</voice></note>
              <backup><duration>6</duration></backup>
              <note><rest><display-step>F</display-step><display-octave>5</display-octave></rest>
                <duration>5</duration><voice>2</voice><stem>up</stem></note>
              <forward><duration>1</duration><voice>2</voice></forward>
              <backup><duration>6</duration></backup>
              <forward><duration>6</duration><voice>3</voice></forward>
            </measure></part></score-partwise>""")
            xh = xml_hygiene(xml_path)
            self.assertEqual(xh["rest_stems"], 1)
            self.assertEqual(xh["empty_voice_forwards"], 1)
            self.assertEqual(xh["non_dyadic_voice_forwards"], 1)
            self.assertEqual(xh["rest_positions"][(0, 4)], 1)
            ly_path = path / "notation.jsonl"
            ly_path.write_text(
                '["header",0,"title","Demo"]\n'
                '["context",1,0,"Staff",""]\n'
                '["context",2,1,"Voice",""]\n'
                '["clef",1,[[0,1],[0,1]],[],["clefs.G",-2,0]]\n'
                '["rest-position",2,[[0,1],[0,1]],[],[4]]\n'
            )
            lh = ly_hygiene(ly_path)
            self.assertEqual(lh["rest_positions"][(0, 4)], 1)


if __name__ == "__main__":
    unittest.main()
