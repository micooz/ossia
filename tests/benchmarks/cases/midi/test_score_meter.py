import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

import json
import tempfile
import unittest
from pathlib import Path

import mido

from score_meter import annotated_meter, barlines, initial_meter


class ScoreMeterTest(unittest.TestCase):
    def test_barline_grid_follows_tempo_changes_and_rejects_unsupported_scores(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "out.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.append(mido.MetaMessage("time_signature", numerator=4, denominator=4, time=0))
            track.append(mido.MetaMessage("end_of_track", time=3840))
            midi.save(path)
            self.assertEqual(barlines(path, "", 4), [0, 2, 4])
            track.insert(1, mido.MetaMessage("set_tempo", tempo=1000000, time=960))
            track[-1].time = 2880
            midi.save(path)
            self.assertEqual(barlines(path, "", 7), [0, 3, 7])
            self.assertEqual(barlines(path, "", 20), [0, 3, 7])
            for source in (r"\partial 4", r"\repeat volta 2 { c4 }", "Timing.measurePosition"):
                with self.assertRaises(ValueError):
                    barlines(path, source, 7)
            track.insert(2, mido.MetaMessage("time_signature", numerator=3, denominator=4, time=960))
            track[-1].time = 1920
            midi.save(path)
            with self.assertRaises(ValueError):
                barlines(path, "", 7)

    def test_requires_explicit_unambiguous_initial_meter(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "out.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.append(mido.MetaMessage("time_signature", numerator=3, denominator=4, time=0))
            track.append(mido.MetaMessage("time_signature", numerator=4, denominator=4, time=480))
            midi.save(path)
            self.assertEqual(initial_meter(path), ([3, 4], [(480, 4, 4)], 480))
            track.insert(0, mido.MetaMessage("time_signature", numerator=2, denominator=4, time=0))
            midi.save(path)
            with self.assertRaises(ValueError):
                initial_meter(path)

    def test_rejects_changing_reference_meter(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "annotation.json"
            path.write_text(json.dumps({"annotations": [{"namespace": "beat_position", "data": [
                {"value": {"num_beats": 4, "beat_units": 4}},
                {"value": {"num_beats": 3, "beat_units": 4}}]}]}))
            with self.assertRaises(ValueError):
                annotated_meter(path)


if __name__ == "__main__":
    unittest.main()
