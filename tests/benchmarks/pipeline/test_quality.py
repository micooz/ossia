from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import unittest
import mido

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))
from quality import Note, assigned, remap_drums, score_grid, verify_route, notation_timeline


class QualityTests(unittest.TestCase):
    def test_drum_mapping_preserves_pitched_keys(self):
        notes = remap_drums([Note(26, 0, 0, True), Note(26, 0, 1)], {"26": 46})
        self.assertEqual([x.pitch for x in notes], [46, 26])

    def test_note_content_and_program_are_distinct(self):
        with TemporaryDirectory() as temp:

            def file(name, program):
                midi = mido.MidiFile()
                track = midi.add_track()
                track.append(mido.Message("program_change", program=program))
                track.append(mido.Message("note_on", note=72))
                track.append(mido.Message("note_off", note=72, time=480))
                path = Path(temp) / name
                midi.save(path)
                return path

            result = assigned(file("ref", 40), file("out", 0), selected=40)
            self.assertEqual(result["onset"]["f1"], 1)
            self.assertEqual(result["family_onset"]["f1"], 0)

    def test_grid_measures_meter_separately(self):
        with TemporaryDirectory() as temp:
            path = Path(temp) / "m.mid"
            ref = Path(temp) / "ref"
            ref.write_text("0\t0\tdb\n0.5\t0\tb\n1\t0\tdb\n1.5\t0\tb\n")
            midi = mido.MidiFile(ticks_per_beat=480)
            midi.add_track().append(mido.MetaMessage("end_of_track", time=1920))
            midi.save(path)
            scores = score_grid(ref, path)
            self.assertEqual(scores["beat"]["f1"], 1)
            self.assertLess(scores["downbeat"]["f1"], 1)
            with self.assertRaises(ValueError):
                notation_timeline(ref)

    def test_explicit_beats_cannot_fallback(self):
        request = {"engine": "ossia", "beatSource": "beat-this"}
        case = dict(midiNotation=request, trial={"mode": "performance"})
        report = dict(midiNotation=request, modelsUsed=[])
        with self.assertRaises(ValueError):
            verify_route(case, report, None, None)
        request["beatSource"] = "auto"
        case["trial"]["mode"] = "auto-enabled"
        verify_route(case, report, None, None)
        with self.assertRaises(ValueError):
            verify_route(case, dict(report, modelsUsed=["duet"]), None, None)
