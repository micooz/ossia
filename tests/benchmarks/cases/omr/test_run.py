import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

original_path = sys.path[:]
from run import inputs
sys.path[:] = original_path


class InputsTest(unittest.TestCase):
    def test_explicit_page_files_are_checked_against_catalog(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "page.png").write_bytes(b"page")
            catalog = {"page.png": {"sha256": hashlib.sha256(b"page").hexdigest(), "bytes": 4}}
            self.assertEqual(inputs({"files": {"jpg": "page.png"}}, root, catalog)["jpg"], (root / "page.png").resolve())
            (root / "page.png").write_bytes(b"changed")
            with self.assertRaises(ValueError):
                inputs({"files": {"jpg": "page.png"}}, root, catalog)

    def test_explicit_page_cannot_escape_data_directory(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(ValueError):
                inputs({"files": {"jpg": "../outside"}}, Path(directory),
                       {"../outside": {"sha256": "", "bytes": 0}})


if __name__ == "__main__":
    unittest.main()
