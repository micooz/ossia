import hashlib
import tempfile
import unittest
import wave
from pathlib import Path

import mido

from rescore_audio import rescore


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class RescoreAudioTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.case_dir = self.root / "case"
        self.case_dir.mkdir()
        with wave.open(str(self.root / "input.wav"), "wb") as wav:
            wav.setnchannels(1)
            wav.setsampwidth(2)
            wav.setframerate(8000)
            wav.writeframes(bytes(16000))
        midi = mido.MidiFile(ticks_per_beat=480)
        track = mido.MidiTrack()
        midi.tracks.append(track)
        track.extend([mido.Message("note_on", note=60, velocity=64, time=0),
                      mido.Message("note_off", note=60, velocity=0, time=480)])
        for name in ("reference.mid", "score.mid"):
            midi.save(self.root / name)
        for name in ("transcription.mid", "output.mid"):
            midi.save(self.case_dir / name)
        self.case = {"id": "case", "modelService": "mobimml-piano", "files": {
            key: {"path": name, "sha256": sha(self.root / name)}
            for key, name in (("input", "input.wav"), ("performance_reference", "reference.mid"), ("reference_midi", "score.mid"))}}

    def test_rescores_both_stages_and_score_without_changing_status(self):
        row = {"id": "case", "status": "error", "transcription_metrics": {}, "playback_performance_metrics": {}, "metrics": {},
               "artifact_sha256": {"transcription.mid": sha(self.case_dir / "transcription.mid"), "output.mid": sha(self.case_dir / "output.mid")}}
        result = rescore({"cases": [row]}, [self.case], self.root, self.root)
        self.assertEqual(row["status"], "error")
        self.assertEqual(row["transcription_metrics"]["onset"]["f1"], 1)
        self.assertEqual(row["playback_performance_metrics"]["onset_and_duration"]["f1"], 1)
        self.assertEqual(row["metrics"]["onset"]["f1"], 1)
        self.assertTrue(result["rescoring"]["artifacts"][0]["artifacts"]["output.mid"]["original_hash_recorded"])

    def test_detects_changed_artifact_and_marks_legacy_hash_unknown(self):
        row = {"id": "case", "status": "error", "transcription_metrics": {}, "artifact_sha256": {"transcription.mid": "wrong"}}
        with self.assertRaisesRegex(ValueError, "artifact SHA-256 mismatch"):
            rescore({"cases": [row]}, [self.case], self.root, self.root)
        row.pop("artifact_sha256")
        result = rescore({"cases": [row]}, [self.case], self.root, self.root)
        self.assertFalse(result["rescoring"]["artifacts"][0]["artifacts"]["transcription.mid"]["original_hash_recorded"])

    def test_rejects_changed_reference(self):
        row = {"id": "case", "status": "error", "playback_performance_metrics": {}}
        (self.root / "reference.mid").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "performance_reference SHA-256 mismatch"):
            rescore({"cases": [row]}, [self.case], self.root, self.root)

    def test_successful_case_requires_both_stages(self):
        row = {"id": "case", "status": "ok", "transcription_metrics": {}}
        with self.assertRaisesRegex(ValueError, "lacks stage metrics"):
            rescore({"cases": [row]}, [self.case], self.root, self.root)

    def test_successful_case_requires_available_score_reference_metric(self):
        row = {"id": "case", "status": "ok", "transcription_metrics": {}, "playback_performance_metrics": {}}
        with self.assertRaisesRegex(ValueError, "lacks score metrics"):
            rescore({"cases": [row]}, [self.case], self.root, self.root)


if __name__ == "__main__":
    unittest.main()
