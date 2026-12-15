from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import unittest
from unittest.mock import patch
import mido

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))
from quality import Note, assigned, remap_drums, score_grid, verify_route, notation_timeline, written


class QualityTests(unittest.TestCase):
    def test_compound_sixteenth_grid_includes_uncertain_beat_times(self):
        with TemporaryDirectory() as temp:
            path = Path(temp) / "m.mid"
            ref = Path(temp) / "ref"
            ref.write_text("0\t0\tdb,6/16\n0.375\t0.375\tbR\n0.75\t0.75\tdb\n")
            midi = mido.MidiFile(ticks_per_beat=480)
            track = midi.add_track()
            track.append(mido.MetaMessage("time_signature", numerator=6, denominator=16))
            track.append(mido.MetaMessage("end_of_track", time=721))
            midi.save(path)
            scores = score_grid(ref, path)
            self.assertEqual(scores["beat"]["matched"], 3)
            self.assertEqual(scores["downbeat"]["f1"], 1)
            ref.write_text("0\t0\tdb,6/16\n0.375\t0.375\tx\n")
            with self.assertRaises(ValueError):
                score_grid(ref, path)

    def test_silent_lead_in_precedes_pickup_and_does_not_add_beats(self):
        with TemporaryDirectory() as temp:
            path = Path(temp) / "m.mid"
            ref = Path(temp) / "ref"
            ref.write_text("1.5\t0\tb\n2\t0\tdb\n2.5\t0\tb\n")
            midi = mido.MidiFile(ticks_per_beat=480)
            track = midi.add_track()
            track.append(mido.MetaMessage("set_tempo", tempo=1000000))
            track.append(mido.MetaMessage("time_signature", numerator=2, denominator=4, time=720))
            track.append(mido.MetaMessage("set_tempo", tempo=500000))
            track.append(mido.MetaMessage("end_of_track", time=1440))
            midi.save(path)
            scores = score_grid(ref, path, pickup=1, lead_ticks=720)
            self.assertEqual(scores["downbeat"]["f1"], 1)
            self.assertEqual(scores["beat"]["f1"], 1)

    def test_negative_position_starts_a_separate_pickup(self):
        with TemporaryDirectory() as temp:
            path = Path(temp) / "trace"
            opening = (
                '["grid",1,[[0,1],[0,1]],[],[[-1,8],[1,2],2,4]]\n'
                '["note",2,[[0,1],[0,1]],[],[[0,4,[0,1]],[[1,8]]]]\n'
            )
            remaining = (
                '["grid",1,[[5,8],[0,1]],[],[[0,1],[1,2],2,4]]\n'
                '["end",1,[[9,8],[0,1]],[],[]]\n'
            )
            path.write_text(opening + remaining)
            _, bars, pickup = notation_timeline(path)
            self.assertEqual(pickup, 0.5)
            self.assertEqual([bar.start for bar in bars], [0, 0.5, 2.5])
            self.assertEqual([bar.length for bar in bars], [0.5, 2, 2])
            grace = '["grid",1,[[0,1],[-1,2]],[],[[0,1],[1,1],4,4]]\n'
            repeated = '["grid",1,[[1,8],[0,1]],[],[[0,1],[1,2],2,4]]\n'
            path.write_text(grace + opening + repeated + remaining)
            self.assertEqual(notation_timeline(path)[1:], (bars, pickup))

    def test_invalid_written_reference_does_not_hide_exported_pickup(self):
        with TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "output.ly").write_text("score")
            reference = directory / "invalid.xml"
            reference.write_text("<")
            trace = directory / "trace"
            trace.write_text(
                '["grid",1,[[0,1],[0,1]],[],[[-1,8],[1,2],2,4]]\n'
                '["note",2,[[0,1],[0,1]],[],[[0,4,[0,1]],[[1,8]]]]\n'
                '["end",1,[[5,8],[0,1]],[],[]]\n'
            )
            with patch("roundtrip.extract", return_value=trace):
                result = written(reference, directory, None)
            self.assertEqual(result["status"], "unavailable")
            self.assertEqual(result["pickup_quarters"], "1/2")

    def test_pickup_grid_accounts_for_tempo_change_and_clock_shift(self):
        with TemporaryDirectory() as temp:
            path = Path(temp) / "m.mid"
            ref = Path(temp) / "ref"
            ref.write_text("1.25\t0\tdb\n1.75\t0\tb\n2.75\t0\tdb\n3.75\t0\tb\n")
            midi = mido.MidiFile(ticks_per_beat=480)
            track = midi.add_track()
            track.append(mido.MetaMessage("time_signature", numerator=2, denominator=4))
            track.append(mido.MetaMessage("set_tempo", tempo=1000000, time=720))
            track.append(mido.MetaMessage("end_of_track", time=1440))
            midi.save(path)
            scores = score_grid(ref, path, pickup=0.5, offset=-1)
            self.assertEqual(scores["downbeat"]["f1"], 0)
            self.assertEqual(scores["aligned_downbeat"]["f1"], 1)
            self.assertEqual(scores["aligned_beat"]["f1"], 1)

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
