import tempfile
import unittest
from pathlib import Path

import mido

from audio_metrics import evaluate_seconds, read_seconds


class AudioMetricsTest(unittest.TestCase):
    def test_tempo_and_clip_are_in_seconds(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "notes.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([
                mido.MetaMessage("set_tempo", tempo=1000000, time=0),
                mido.Message("note_on", note=60, velocity=64, time=480),
                mido.Message("note_off", note=60, velocity=0, time=480),
            ])
            midi.save(path)
            full = read_seconds(path)
            clipped = read_seconds(path, 1.5)
            self.assertEqual(float(full[0].start), 1.0)
            self.assertEqual(float(clipped[0].duration), 0.5)
            result = evaluate_seconds(full, clipped)
            self.assertEqual(result["onset"]["f1"], 1)
            self.assertEqual(result["onset_and_duration"]["f1"], 0)


if __name__ == "__main__":
    unittest.main()
