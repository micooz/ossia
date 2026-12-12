import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

original_path = sys.path[:]
from run import inputs, read_source
sys.path[:] = original_path


class SourceReadTest(unittest.TestCase):
    def test_read_multibyte_source_across_pages_at_one_hash(self):
        remainder = {"byteStart": 3, "byteEnd": 5}
        end = {"line": 2, "column": 2, "byte": 5}

        def call(command, args):
            self.assertEqual(command, "read-source")
            self.assertEqual(args["expectedSourceHash"], "base")
            if "start" not in args:
                return {"span": {"byteStart": 0}, "content": "谱", "next": remainder, "complete": False}
            self.assertEqual(args["start"], {"kind": "span", "span": remainder})
            return {"span": {"byteStart": 3, "end": end}, "content": "\nc", "complete": True, "totalBytes": 5}

        self.assertEqual(read_source(call, "doc", "base"), ("谱\nc", end))

    def test_read_rejects_nonadvancing_pages(self):
        page = {"span": {"byteStart": 0}, "content": "", "next": {"byteStart": 0}, "complete": False}
        with self.assertRaisesRegex(ValueError, "incomplete source page"):
            read_source(lambda *_: page, "doc", "base")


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
