import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

from capture_piano import capture, verify
from beat_quality import digest


class CaptureTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.saved = self.root / "saved"
        self.saved.mkdir()

    def test_hard_links_survive_scratch_cleanup_and_worker_writes(self):
        for i in range(2):
            path = self.root / "run/scratch" / str(i)
            path.mkdir(parents=True)
            wave = path / "recording.wav"
            peaks = path / "beats.json"
            wave.write_bytes(b"piano")
            peaks.write_text("{")
            capture(self.root, self.saved)
            capture(self.root, self.saved)
            with peaks.open("a") as stream:
                stream.write('"activations": {"views": [], "frames": 1}}')
            wave.unlink()
            peaks.unlink()
        target = self.root / "result.json"
        info = verify(self.saved, target)
        self.assertEqual(info["activations_sha256"], digest(target))
        self.assertEqual(info["recording_sha256"], digest(self.saved / "0.wav"))
        self.assertEqual(info["observations"], 2)

    def test_missing_and_inconsistent_captures_do_not_publish_activations(self):
        target = self.root / "result.json"
        with self.assertRaises(ValueError):
            verify(self.saved, target)
        for i in range(2):
            (self.saved / f"{i}.wav").write_bytes(b"audio")
            (self.saved / f"{i}.json").write_text(json.dumps({"run": i}))
        with self.assertRaises(ValueError):
            verify(self.saved, target)
        (self.saved / "1.json").write_text((self.saved / "0.json").read_text())
        (self.saved / "1.wav").write_bytes(b"different")
        with self.assertRaises(ValueError):
            verify(self.saved, target)
        self.assertFalse(target.exists())


if __name__ == "__main__":
    unittest.main()
