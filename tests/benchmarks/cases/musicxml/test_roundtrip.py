from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "benchmarks/pipeline"))
sys.path.insert(0, str(ROOT / "benchmarks/cases/musicxml"))

from roundtrip import compare, sounding_notes


class RoundtripTest(unittest.TestCase):
    def test_ties_merge_within_voice_preserving_multiplicity(self):
        first = (60, 0, 1, "1", "1", True)
        second = (60, 1, 1, "1", "1", False)
        self.assertEqual(sounding_notes([first, second] * 2), {(60, 0, 2): 2})
        with self.assertRaisesRegex(ValueError, "unresolved tie"):
            sounding_notes([first, (60, 1, 1, "2", "1", False)])

    def test_tie_to_grace_consumes_only_a_matching_release(self):
        with tempfile.TemporaryDirectory() as tmp:
            source, xml = Path(tmp) / "score", Path(tmp) / "score.musicxml"
            source.write_text(
                '["note",1,[[0,1],[0,1]],[],[[0,4,[0,1]],[[1,4]]]]\n'
                '["tied-head",1,[[0,1],[0,1]],[],[[0,4,[0,1]]]]\n'
                '["note",1,[[1,4],[-1,16]],[],[[0,4,[0,1]],[[1,16]]]]\n'
                '["tied-stop",1,[[1,4],[-1,16]],[],[[0,4,[0,1]]]]\n'
                '["grid",1,[[0,1],[0,1]],[],[4,4]]')
            prefix = """<score-partwise><part id="P1"><measure><note>
                <pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
                <tie type="start"/></note>"""
            grace = """<note><grace/><pitch><step>C</step><octave>4</octave></pitch>
                <tie type="stop"/><voice>1</voice><staff>1</staff></note>"""
            suffix = "</measure></part></score-partwise>"
            midi = {"notes": [(60, 0, 1)], "pedal": []}
            xml.write_text(prefix + grace + suffix)
            result = compare(source, xml, source, midi, midi)
            self.assertEqual(result["status"], "ok")
            self.assertEqual(result["notes"], 1)
            for changed in (grace.replace(">C<", ">D<"), grace.replace('type="stop"', 'type="start"'),
                            grace.replace("1</voice>", "2</voice>"), grace.replace("1</staff>", "2</staff>"),
                            "<forward><duration>1</duration></forward>" + grace):
                xml.write_text(prefix + changed + suffix)
                with self.assertRaisesRegex(ValueError, "unresolved tie"):
                    compare(source, xml, source, midi, midi)

    def test_actual_content_gates_success(self):
        with tempfile.TemporaryDirectory() as tmp:
            source, xml, imported = (Path(tmp) / name for name in ("before", "score.musicxml", "after"))
            note = '["note",1,[[0,1],[0,1]],[],[[0,4,[0,1]],[[1,4]]]]'
            grid = '["grid",1,[[0,1],[0,1]],[],[4,4]]'
            source.write_text(note + "\n" + grid)
            imported.write_text(source.read_text())
            xml.write_text("""<score-partwise><part id="P1"><measure><note>
                <pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
                </note></measure></part></score-partwise>""")
            midi = {"notes": [(60, 0, 1)], "pedal": []}
            pressed = dict(midi, pedal=[(0, 0, 127)])
            for before, after in [(pressed, midi), (midi, pressed)]:
                result = compare(source, xml, imported, before, after)
                self.assertEqual(result["status"], "mismatch")
                self.assertFalse(result["checks"]["pedal"])
                self.assertEqual(result["pedal_roundtrip"]["first_difference"]["index"], 0)
            self.assertEqual(compare(source, xml, imported, pressed, pressed)["status"], "ok")
            self.assertEqual(compare(source, xml, imported, midi, midi)["status"], "ok")
            xml.write_text(xml.read_text().replace(">C<", ">D<"))
            imported.write_text(note.replace("[0,4,", "[1,4,") + "\n" + grid.replace("4,4", "3,4")
                                + '\n["slur-event",1,[[0,1],[0,1]],[],[-1,1,0]]')
            result = compare(source, xml, imported, midi, dict(midi, notes=midi["notes"] * 2))
            self.assertEqual(result["status"], "mismatch")
            self.assertEqual(set(result["checks"]), {
                "xml_notes", "reimport_notes", "midi_notes", "measure_grid", "slur_endpoints",
                "rest_stems_absent", "empty_voice_forwards_absent", "non_dyadic_voice_forwards_absent",
                "visible_dynamics", "hidden_meters", "rest_positions",
            })
            for key in ("xml_notes", "reimport_notes", "midi_notes", "measure_grid", "slur_endpoints"):
                self.assertFalse(result["checks"][key])

    def test_hygiene_and_fidelity_checks(self):
        with tempfile.TemporaryDirectory() as tmp:
            source, xml, imported = (Path(tmp) / name for name in ("before", "score.musicxml", "after"))
            source_lines = "\n".join([
                '["context",1,0,"Staff",""]',
                '["context",2,1,"Voice",""]',
                '["clef",1,[[0,1],[0,1]],[],["clefs.G",-2,0]]',
                '["time-signature-visible",1,[[0,1],[0,1]],[],[false]]',
                '["dynamic",2,[[0,1],[0,1]],[],["f",true]]',
                '["dynamic",2,[[1,4],[0,1]],[],["p",false]]',
                '["note",2,[[0,1],[0,1]],[],[[0,4,[0,1]],[[1,4]]]]',
                '["rest-position",2,[[1,4],[0,1]],[],[4]]',
                '["grid",1,[[0,1],[0,1]],[],[4,4]]',
            ])
            source.write_text(source_lines)
            imported.write_text(source_lines)
            clean_xml = """<score-partwise><part id="P1"><measure number="1">
                <attributes><divisions>1</divisions>
                  <time print-object="no"><beats>4</beats><beat-type>4</beat-type></time>
                  <clef><sign>G</sign><line>2</line></clef>
                </attributes>
                <direction><direction-type><dynamics><f/></dynamics></direction-type></direction>
                <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice></note>
                <note><rest><display-step>F</display-step><display-octave>5</display-octave></rest><duration>1</duration><voice>1</voice></note>
            </measure></part></score-partwise>"""
            midi = {"notes": [(60, 0, 1)], "pedal": []}

            xml.write_text(clean_xml)
            clean = compare(source, xml, imported, midi, midi)
            self.assertEqual(clean["status"], "ok")
            self.assertTrue(all(clean["checks"].values()))
            self.assertEqual(clean["export_hygiene"]["rest_stems"], 0)
            self.assertEqual(clean["export_hygiene"]["empty_voice_forwards"], 0)
            self.assertEqual(clean["export_hygiene"]["non_dyadic_voice_forwards"], 0)
            self.assertEqual(clean["export_hygiene"]["xml_dynamics"], 1)
            self.assertEqual(clean["export_hygiene"]["hidden_meters_xml"], 1)
            self.assertEqual(clean["export_hygiene"]["rest_positions_xml"], 1)

            dirty_xml = clean_xml.replace(
                "<divisions>1</divisions>", "<divisions>3</divisions>"
            ).replace(
                "<duration>1</duration>", "<duration>3</duration>"
            ).replace(
                'print-object="no"', ""
            ).replace(
                "<dynamics><f/></dynamics>", "<dynamics><f/></dynamics></direction-type></direction>"
                "<direction><direction-type><dynamics><p/></dynamics>"
            ).replace(
                "<rest><display-step>F</display-step><display-octave>5</display-octave></rest><duration>3</duration><voice>1</voice></note>",
                "<rest/><duration>2</duration><voice>1</voice><stem>up</stem></note><forward><duration>1</duration><voice>1</voice></forward>",
            ).replace(
                "</measure>",
                "<backup><duration>6</duration></backup><forward><duration>6</duration><voice>2</voice></forward></measure>",
            )
            xml.write_text(dirty_xml)
            dirty = compare(source, xml, imported, midi, midi)
            self.assertEqual(dirty["status"], "mismatch")
            for key in ("rest_stems_absent", "empty_voice_forwards_absent",
                        "non_dyadic_voice_forwards_absent", "visible_dynamics",
                        "hidden_meters", "rest_positions"):
                self.assertFalse(dirty["checks"][key], key)
            self.assertEqual(dirty["export_hygiene"]["rest_stems"], 1)
            self.assertEqual(dirty["export_hygiene"]["empty_voice_forwards"], 1)
            self.assertEqual(dirty["export_hygiene"]["non_dyadic_voice_forwards"], 1)
            self.assertEqual(dirty["export_hygiene"]["xml_dynamics"], 2)
            self.assertEqual(dirty["export_hygiene"]["hidden_meters_xml"], 0)
            self.assertEqual(dirty["export_hygiene"]["rest_positions_xml"], 0)


if __name__ == "__main__":
    unittest.main()
