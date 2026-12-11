import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/synthetic"))

import copy
import os
import subprocess
import sys
import tempfile
import unittest
import wave
from pathlib import Path

from generate import make_audio, private_path_allowed
from score import create, musicxml
from validate import validate


class ScenarioIsolationTest(unittest.TestCase):
    @unittest.skipUnless(os.name == "posix", "POSIX owner permissions required")
    def test_only_owner_restricted_private_directory_is_allowed_in_repository(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp).resolve()
            private = repo / "benchmarks/dataset/data/private"
            private.mkdir(parents=True, mode=0o700)
            self.assertTrue(private_path_allowed(private / "new", repo))
            self.assertFalse(private_path_allowed(repo / "elsewhere", repo))
            private.chmod(0o755)
            self.assertFalse(private_path_allowed(private / "new", repo))

    def test_private_scenarios_cannot_be_written_inside_repository(self):
        repo = Path(__file__).resolve().parents[3]
        with tempfile.TemporaryDirectory() as tmp:
            result = subprocess.run(
                [sys.executable, str(repo / "benchmarks/synthetic/generate.py"),
                 "--output", str(Path(tmp) / "private"), "--split", "test", "--seed", "123",
                 "--cases-dir", str(repo / "benchmarks/cases/private-test"),
                 "--lilypond", "unused", "--pdftoppm", "unused"],
                capture_output=True, text=True,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("test scenarios must be outside the repository", result.stderr)


class DatasetValidationTest(unittest.TestCase):
    def setUp(self):
        self.case = {"id": "a", "kind": "real", "split": "development", "source_groups": ["work-a"],
                     "files": {"input": {"path": "a", "sha256": "a" * 64}},
                     "source": {"url": "https://example.org", "license": "CC0", "first_publication": "2026-02-01",
                                "publication_evidence": "https://example.org/date"},
                     "models": [{"model": "example", "version": "1", "checked_on": "2026-12-11",
                                 "overlap": "post-training-evidence", "training_cutoff": "2026-01-01",
                                 "evidence": "https://example.org/model"}]}

    def test_rejects_cross_split_source_even_through_splice(self):
        other = copy.deepcopy(self.case)
        other.update(id="b", split="test", source_groups=["work-b", "work-a"])
        with self.assertRaisesRegex(ValueError, "crosses splits"):
            validate({"version": 1, "cases": [self.case, other]})

    def test_rejects_post_training_without_postdated_source(self):
        self.case["models"][0]["training_cutoff"] = "2026-02-01"
        with self.assertRaisesRegex(ValueError, "does not postdate"):
            validate({"version": 1, "cases": [self.case]})

    def test_unknown_overlap_does_not_assert_independence(self):
        self.case["models"][0] = {"model": "example", "version": "1", "checked_on": "2026-12-11", "overlap": "unknown"}
        self.assertEqual(validate({"version": 1, "cases": [self.case]})["cases"], 1)

    def test_unknown_publication_cannot_be_claimed_post_training(self):
        self.case["source"]["first_publication"] = None
        with self.assertRaisesRegex(ValueError, "does not postdate"):
            validate({"version": 1, "cases": [self.case]})

    def test_rejects_path_traversal(self):
        self.case["files"] = {"input": {"path": "../outside", "sha256": "a" * 64}}
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaisesRegex(ValueError, "outside dataset"):
                validate({"version": 1, "cases": [self.case]}, Path(tmp))

    def test_duplicate_file_content_cannot_cross_splits(self):
        self.case["files"] = {"input": {"path": "a", "sha256": "a" * 64}}
        other = copy.deepcopy(self.case)
        other.update(id="b", split="test", source_groups=["work-b"])
        with self.assertRaisesRegex(ValueError, "file hash crosses splits"):
            validate({"version": 1, "cases": [self.case, other]})

    def test_audio_is_deterministic(self):
        events = {"beats": 4, "events": [{"pitch": 60, "rest": False, "measure": 1, "onset_ticks": 0, "duration_ticks": 4},
                                         {"pitch": 64, "rest": False, "measure": 1, "onset_ticks": 4, "duration_ticks": 4}]}
        with tempfile.TemporaryDirectory() as a, tempfile.TemporaryDirectory() as b:
            make_audio(events, Path(a), 42)
            make_audio(events, Path(b), 42)
            for name in ("audio.wav", "audio-noise.wav", "performance.mid"):
                self.assertEqual((Path(a) / name).read_bytes(), (Path(b) / name).read_bytes())
            with wave.open(str(Path(a) / "audio.wav"), "rb") as original, wave.open(str(Path(a) / "audio-splice.wav"), "rb") as splice:
                self.assertEqual(splice.getnframes(), original.getnframes() * 2)
            import mido
            def notes(name):
                midi = mido.MidiFile(Path(a) / name)
                absolute = 0
                result = []
                for message in midi.tracks[0]:
                    absolute += message.time
                    if message.type == "note_on" and message.velocity:
                        result.append((absolute, message.note))
                return result
            baseline = notes("performance.mid")
            spliced = notes("performance-splice.mid")
            self.assertEqual(len(spliced), 2 * len(baseline))
            self.assertEqual(spliced[:len(baseline)], baseline)
            self.assertEqual(spliced[len(baseline):], [(tick + 8160, pitch) for tick, pitch in baseline])
            self.assertLessEqual(len(notes("performance-crop.mid")), len(notes("performance.mid")))

    def test_generated_score_measures_fill_each_staff(self):
        examples = [create(seed) for seed in range(1211, 1216)]
        self.assertEqual({score["beats"] for score in examples}, {3, 4})
        self.assertEqual({score["staves"] for score in examples}, {1, 2})
        self.assertTrue(any(event["rest"] for score in examples for event in score["events"]))
        self.assertTrue(any(event["duration_ticks"] == 6 for score in examples for event in score["events"]))
        for score in examples:
            for staff in range(1, score["staves"] + 1):
                for measure in range(1, 5):
                    events = [e for e in score["events"] if e["staff"] == staff and e["measure"] == measure]
                    self.assertEqual(sum(e["duration_ticks"] for e in events), score["beats"] * 4)
            self.assertEqual(len(musicxml(score).findall("./part/measure")), 4)


if __name__ == "__main__":
    unittest.main()
