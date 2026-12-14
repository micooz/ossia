from pathlib import Path
import hashlib
import io
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/dataset"))
import recordings


class RecordingTest(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.source = io.BytesIO()
        with zipfile.ZipFile(self.source, "w") as archive:
            archive.writestr("midi/example_1.mid", b"midi")
            archive.writestr("wav/example_1.wav", b"wav")
        pair = ("example", "wav/example_", "midi/example_",
                hashlib.sha256(b"wav").hexdigest(), hashlib.sha256(b"midi").hexdigest())
        pairs = patch.object(recordings, "pairs", return_value=[pair])
        pairs.start()
        self.addCleanup(pairs.stop)
        self.directory = self.root / "audio/smd/example"

    def test_cached_and_offline_verification_do_not_touch_the_network(self):
        with patch.object(recordings, "RangeReader", return_value=self.source), patch.object(
            recordings, "excerpt", side_effect=lambda archive, name, output: output.write_bytes(archive.read(name))
        ):
            recordings.run("smd", self.root)
        with patch.object(recordings, "RangeReader", side_effect=AssertionError("network")):
            recordings.run("smd", self.root)
            recordings.run("smd", self.root, verify=True)
            path = self.directory / "audio.wav"
            path.write_bytes(b"other")
            for verify in (True, False):
                with self.assertRaises(ValueError):
                    recordings.run("smd", self.root, verify)
            self.assertEqual(path.read_bytes(), b"other")

    def test_rejects_an_unpinned_clip_and_keeps_verified_midi(self):
        with patch.object(recordings, "RangeReader", return_value=self.source), patch.object(
            recordings, "excerpt", side_effect=lambda archive, name, output: output.write_bytes(b"wrong")
        ), self.assertRaisesRegex(ValueError, "SHA-256"):
            recordings.run("smd", self.root)
        self.assertEqual([p.name for p in self.directory.iterdir()], ["performance.mid"])

    def test_missing_input_fails_offline(self):
        with patch.object(recordings, "RangeReader", side_effect=AssertionError("network")), self.assertRaises(ValueError):
            recordings.run("smd", self.root, verify=True)


if __name__ == "__main__":
    unittest.main()
