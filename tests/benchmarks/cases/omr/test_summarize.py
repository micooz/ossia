import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from summarize import summary, write_report


class SummaryTest(unittest.TestCase):
    def test_incompatible_runs_do_not_replace_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = {key: "same" for key in (
                "cli_sha256", "engine_resources_sha256", "cases_sha256", "sample_catalog_sha256",
                "runner_sha256", "backend_helper_sha256", "scorer_sha256", "pitch_scorer_sha256", "midi_reader_sha256",
                "input_deriver_sha256", "input_mode", "converter", "os", "machine", "python", "mido", "pillow")}
            manifest.update(service="homr", model_revision_directory="rev", model_sha256={"file": "hash"},
                            tessdata_sha256={}, enhancement_sha256={}, input_ids=["a"])
            results = {"requested": 1, "attempted": 1, "cases": [{"id": "a", "status": "error",
                       "input_sha256": {"jpg": "hash"}, "derived_input_sha256": "hash"}]}
            for name in ("one", "two"):
                directory = root / name
                directory.mkdir()
                (directory / "manifest.json").write_text(json.dumps(manifest))
                (directory / "results.json").write_text(json.dumps(results))
            target = root / "report.json"
            target.write_text("original")
            command = [sys.executable, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/omr/summarize.py"), "--require-comparable",
                       "--run", "one", str(root / "one"), "--run", "two", str(root / "two"),
                       "--output", str(target)]
            subprocess.run(command, check=True, capture_output=True)
            self.assertTrue(json.loads(target.read_text())["comparison"]["comparable"])
            manifest["cli_sha256"] = "different"
            (root / "two/manifest.json").write_text(json.dumps(manifest))
            target.write_text("original")
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            self.assertEqual(target.read_text(), "original")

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
            (root / "case/import-confirmed.json").write_text(json.dumps({"error": {
                "code": "conflict", "message": "/private/input"
            }}))
            result = summary("sample", root)
            self.assertEqual(result["cases"][0]["import_error"]["reason"], "omr-process")
            self.assertEqual(result["cases"][0]["confirmation_error"], {"code": "conflict"})
            self.assertNotIn("/private/", json.dumps(result))
            self.assertNotIn("private/file", json.dumps(result))


if __name__ == "__main__":
    unittest.main()
