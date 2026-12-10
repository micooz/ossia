import json
import tempfile
import unittest
from pathlib import Path

from summarize import summary, write_report


class SummaryTest(unittest.TestCase):
    def test_report_replaces_current_result_and_preserves_it_on_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "summary.json"
            target.write_text('{"old": true}\n')
            write_report(target, {"new": True})
            self.assertEqual(json.loads(target.read_text()), {"new": True})
            with self.assertRaises(TypeError):
                write_report(target, {"bad": object()})
            self.assertEqual(json.loads(target.read_text()), {"new": True})

    def test_private_paths_and_backend_diagnostics_are_not_published(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "case").mkdir()
            (root / "manifest.json").write_text(json.dumps({"model_sha256": {}, "untracked_file_sha256": {"private/file": "x"}}))
            (root / "results.json").write_text(json.dumps({"requested": 1, "cases": [{
                "id": "case", "status": "error", "error": "/private/input",
                "playback": {"reference_status": "unavailable", "reference_error": "/private/reference"},
                "exports": {"pdf": {"status": "error", "error": {"path": "/private/output"}}},
            }]}))
            (root / "case/import-initial.json").write_text(json.dumps({"error": {
                "code": "compile-failed", "detail": {"reason": "omr-process", "path": "/private/input"}
            }}))
            result = summary("sample", root)
            self.assertEqual(result["cases"][0]["import_error"]["reason"], "omr-process")
            self.assertNotIn("/private/", json.dumps(result))
            self.assertNotIn("private/file", json.dumps(result))


if __name__ == "__main__":
    unittest.main()
