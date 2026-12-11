import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from summarize_exploratory import summarize


class SummaryTest(unittest.TestCase):
    def test_rejects_modified_recognition_artifact(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "one").mkdir()
            (root / "one" / "recognized.musicxml").write_text("changed")
            expected = hashlib.sha256(b"original").hexdigest()
            (root / "results.json").write_text(json.dumps({"requested": 1, "attempted": 1, "completed": 1,
                "cases": [{"id": "one", "status": "ok", "recognized_sha256": expected}]}))
            (root / "manifest.json").write_text(json.dumps({"input_ids": ["one"]}))
            with self.assertRaisesRegex(ValueError, "artifact hash mismatch"):
                summarize([("test", root)])

    def test_rejects_missing_cases(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "results.json").write_text(json.dumps({"requested": 2, "attempted": 1, "completed": 1,
                "cases": [{"id": "one", "status": "ok"}]}))
            (root / "manifest.json").write_text(json.dumps({"input_ids": ["one", "two"]}))
            with self.assertRaisesRegex(ValueError, "incomplete"):
                summarize([("test", root)])


if __name__ == "__main__":
    unittest.main()
