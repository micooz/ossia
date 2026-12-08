import hashlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from catalog import target_path, valid
from fetch import fetch


class FetchTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.content = b"a known sample"
        self.entry = {"path": "group/sample.bin", "url": "https://example.test/sample", "bytes": len(self.content),
                      "sha256": hashlib.sha256(self.content).hexdigest()}

    def test_download_and_reuse(self):
        with patch("fetch.urllib.request.urlopen", return_value=io.BytesIO(self.content)):
            fetch(self.entry, self.root)
        self.assertTrue(valid(self.root / self.entry["path"], self.entry))
        with patch("fetch.urllib.request.urlopen", side_effect=AssertionError("unnecessary download")):
            fetch(self.entry, self.root)

    def test_rejects_unexpected_download_without_leaving_file(self):
        with patch("fetch.urllib.request.urlopen", return_value=io.BytesIO(b"wrong")):
            with self.assertRaises(ValueError):
                fetch(self.entry, self.root)
        self.assertFalse((self.root / self.entry["path"]).exists())
        self.assertEqual(list((self.root / "group").iterdir()), [])

    def test_does_not_replace_existing_file(self):
        target = self.root / self.entry["path"]
        target.parent.mkdir()
        target.write_bytes(b"user file")
        with self.assertRaises(ValueError):
            fetch(self.entry, self.root)
        self.assertEqual(target.read_bytes(), b"user file")

    def test_checked_in_fixture_is_copied_and_checked(self):
        fixture = self.root / "fixtures" / "sample.bin"
        fixture.parent.mkdir()
        fixture.write_bytes(self.content)
        self.entry["source_file"] = "fixtures/sample.bin"
        with patch("fetch.ROOT", self.root):
            fetch(self.entry, self.root / "output")
        self.assertTrue(valid(self.root / "output" / self.entry["path"], self.entry))

    def test_refuses_path_escape(self):
        with self.assertRaises(ValueError):
            target_path(self.root, {"path": "../outside"})


if __name__ == "__main__":
    unittest.main()
