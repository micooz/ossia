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
            midi = [(60, 0, 1)]
            self.assertEqual(compare(source, xml, imported, midi, midi)["status"], "ok")
            xml.write_text(xml.read_text().replace(">C<", ">D<"))
            imported.write_text(note.replace("[0,4,", "[1,4,") + "\n" + grid.replace("4,4", "3,4")
                                + '\n["slur-event",1,[[0,1],[0,1]],[],[-1,1]]')
            result = compare(source, xml, imported, midi, midi * 2)
            self.assertEqual(result["status"], "mismatch")
            self.assertEqual(set(result["checks"]), {"xml_notes", "reimport_notes", "midi_notes",
                                                     "measure_grid", "slur_endpoints"})
            self.assertFalse(any(result["checks"].values()))


if __name__ == "__main__":
    unittest.main()
