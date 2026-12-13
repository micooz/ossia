import json
import sys
import tempfile
import unittest
import wave
from fractions import Fraction
from pathlib import Path

import mido

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

from diagnose_timing import diagnose, timing
from metrics import Note
from rescore_audio import digest


def notes(*starts):
    return [Note(60, Fraction(start), Fraction(1, 4)) for start in starts]


class TimingTest(unittest.TestCase):
    def test_shifts_to_transcription_without_stretching_or_reordering(self):
        playback = notes(6, 4, 8)
        result = timing(notes(1, 2, 3), notes(2, 1, 3), playback)
        self.assertEqual(result["playback_minus_transcription_seconds"], 3)
        self.assertEqual(result["playback_to_transcription_span"], 2)
        self.assertEqual(result["playback_onset"]["matched"], 0)
        self.assertEqual(result["shifted_onset"]["matched"], 2)
        self.assertEqual(playback, notes(6, 4, 8))

    def test_first_transcribed_note_can_be_wrong(self):
        result = timing(notes(0, 1, 2), notes("0.5", 1, 2), notes(0, 1, 2))
        self.assertEqual(result["playback_onset"]["f1"], 1)
        self.assertEqual(result["shifted_onset"]["f1"], 0)

    def test_empty_tracks_and_simultaneous_onsets(self):
        for tracks in (([], notes(1), notes(1)), (notes(1), [], notes(1)), (notes(1), notes(1), [])):
            result = timing(*tracks)
            self.assertIsNone(result["shifted_onset"])
            self.assertIsNone(result["playback_to_transcription_span"])
        result = timing(notes(1), notes(1, 1), notes("1.05", "1.05"))
        self.assertIsNone(result["playback_to_transcription_span"])
        self.assertEqual(result["playback_onset"]["matched"], 1)


class RetainedRunTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        with wave.open(str(self.root / "input.wav"), "wb") as wav:
            wav.setparams((1, 2, 8000, 0, "NONE", ""))
            wav.writeframes(bytes(16000))
        (self.root / "ok").mkdir()
        midi = mido.MidiFile()
        track = midi.add_track()
        track.append(mido.Message("note_on", note=60, time=0))
        track.append(mido.Message("note_off", note=60, time=240))
        midi.save(self.root / "ok/output.mid")
        midi.save(self.root / "ok/transcription.mid")
        # Only the reference contains a second note beyond the WAV boundary.
        track.append(mido.Message("note_on", note=60, time=1000))
        track.append(mido.Message("note_off", note=60, time=240))
        midi.save(self.root / "reference.mid")
        files = {key: {"path": name, "sha256": digest(self.root / name)}
                 for key, name in (("input", "input.wav"), ("performance_reference", "reference.mid"))}
        self.manifest = self.root / "manifest.json"
        self.manifest.write_text(json.dumps([{"id": key, "modelService": "test", "files": files}
                                             for key in ("ok", "failed")]))
        onset = {"reference": 1, "output": 1, "matched": 1, "f1": 1, "precision": 1, "recall": 1}
        self.row = {"id": "ok", "status": "ok", "transcription_metrics": {"onset": onset},
                    "playback_performance_metrics": {"onset": onset.copy()},
                    "input_sha256": {key: value["sha256"] for key, value in files.items()},
                    "artifact_sha256": {p.name: digest(p) for p in (self.root / "ok").iterdir()}}
        self.failed = {"id": "failed", "status": "error", "stage": "import"}

    def run_cases(self, *rows):
        recorded = {"manifest_sha256": digest(self.manifest), "cases": rows}
        (self.root / "results.json").write_text(json.dumps(recorded))
        return diagnose(self.root, self.root)

    def test_clips_reference_and_retains_failures(self):
        report = self.run_cases(self.row, self.failed)
        self.assertEqual(report["cases"][0]["shifted_onset"]["reference"], 1)
        self.assertEqual(report["cases"][1]["status"], "error")
        self.assertEqual(report["cases"][1]["stage"], "import")

    def test_requires_exact_cohort(self):
        for rows in ((self.row,), (self.failed, self.failed)):
            with self.assertRaisesRegex(ValueError, "case IDs"):
                self.run_cases(*rows)

    def test_rejects_changed_manifest_and_missing_artifact_hash(self):
        self.run_cases(self.row, self.failed)
        original = self.manifest.read_text()
        self.manifest.write_text(original + "\n")
        with self.assertRaisesRegex(ValueError, "manifest SHA-256"):
            diagnose(self.root, self.root)
        self.manifest.write_text(original)
        del self.row["artifact_sha256"]["output.mid"]
        with self.assertRaisesRegex(ValueError, "artifact SHA-256"):
            self.run_cases(self.row, self.failed)

    def test_rejects_stale_scores_and_changed_files(self):
        self.row["transcription_metrics"]["onset"]["matched"] = 0
        with self.assertRaisesRegex(ValueError, "onset"):
            self.run_cases(self.row, self.failed)
        self.row["transcription_metrics"]["onset"]["matched"] = 1
        for name in ("input.wav", "reference.mid", "ok/output.mid", "ok/transcription.mid"):
            path = self.root / name
            original = path.read_bytes()
            path.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                self.run_cases(self.row, self.failed)
            path.write_bytes(original)


if __name__ == "__main__":
    unittest.main()
