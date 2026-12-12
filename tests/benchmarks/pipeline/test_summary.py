import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from summarize import summarize
from compare_midi import compare


class SummaryTest(unittest.TestCase):
    def test_missing_cases_remain_visible(self):
        files = {key: {"sha256": "same"} for key in ("input", "reference_midi", "reference_visual")}
        cases = [{"id": name, "files": files} for name in ("a", "b")]
        base = {"metrics_sha256": "same", "cases": [{"id": name, "status": "ok"} for name in ("a", "b")]}
        after = {**base, "cases": base["cases"][:1]}
        rows = compare(base, after, cases, cases)
        self.assertEqual({row["id"] for row in rows}, {"a", "b"})
        self.assertFalse(next(row for row in rows if row["id"] == "b")["comparable"])

    def test_summary_rejects_changed_artifacts_and_omits_private_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / "manifest.json"
            manifest.write_text(json.dumps([{"id": "a", "files": {"input": {"path": "/Users/private/input.wav", "sha256": "abc"}}}]))
            directory = root / "a"
            directory.mkdir()
            (directory / "output.mid").write_bytes(b"changed")
            result = root / "results.json"
            result.write_text(json.dumps({"manifest_sha256": hashlib.sha256(manifest.read_bytes()).hexdigest(), "rescoring": {"private": "/Users/private/trace"},
                "cases": [{"id": "a", "status": "error", "error": "/Users/private/file", "report": {"losses": ["/Users/private/loss"], "audioModel": {"model": "name", "private": "/Users/private/model"}}, "artifact_sha256": {"output.mid": "wrong"}}]}))
            with self.assertRaisesRegex(ValueError, "artifact SHA-256 mismatch"):
                summarize(result, manifest)
            value = json.loads(result.read_text())
            value["cases"][0].pop("artifact_sha256")
            result.write_text(json.dumps(value))
            summary = summarize(result, manifest)
            self.assertNotIn("/Users/private", json.dumps(summary))
            self.assertEqual(summary["cases"][0]["export_integrity"]["output.mid"], "unverified")

    def test_requires_complete_matching_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / "manifest.json"
            manifest.write_text(json.dumps([{"id": "a", "files": {}}, {"id": "b", "files": {}}]))
            result = root / "results.json"
            result.write_text(json.dumps({"manifest_sha256": hashlib.sha256(manifest.read_bytes()).hexdigest(), "cases": [{"id": "a", "status": "ok"}]}))
            with self.assertRaisesRegex(ValueError, "incomplete"):
                summarize(result, manifest)
            manifest.write_text("[]")
            with self.assertRaisesRegex(ValueError, "manifest"):
                summarize(result, manifest)

    def test_auto_and_duet_require_matching_models(self):
        files = {key: {"sha256": "same"} for key in ("input", "reference_midi", "reference_visual")}
        for options, model_key in (({"engine": "ossia", "beatSource": "auto"}, "beat_model_sha256"), ({"engine": "duet"}, "duet_model_sha256")):
            case = {"id": "a", "files": files, "midiNotation": options}
            result = {"metrics_sha256": "same", "runner_sha256": "runner", "backend_helper_sha256": "backend", "engine_manifest_sha256": "engine", "platform": "os",
                      "machine": "arch", "python": "3", "scoring_environment": {"mido": "1", "python": "3", "machine": "arch", "platform": "os"}, "cli_sha256": "cli",
                      "cases": [{"id": "a", "status": "ok", "input_sha256": {key: "same" for key in files}}]}
            result['musicxml_converter'] = 'lilypond'
            result['cases'][0]['musicxmlConverter'] = 'lilypond'
            result['cases'][0]['report'] = {'musicxmlConverter': 'lilypond'}
            self.assertFalse(compare(result, result, [case], [case])[0]["comparable"])
            result[model_key] = {"model": "hash"}
            self.assertTrue(compare(result, result, [case], [case])[0]["comparable"])
            without_backend = {key: value for key, value in result.items() if key != "backend_helper_sha256"}
            self.assertFalse(compare(without_backend, without_backend, [case], [case])[0]["comparable"])
            changed = {**result, model_key: {"model": "new"}}
            self.assertFalse(compare(result, changed, [case], [case])[0]["comparable"])
            paired = compare(result, changed, [case], [case], vary=["model"])[0]
            self.assertTrue(paired["comparable"])
            self.assertEqual(paired["changes"][0]["field"], model_key)
            self.assertFalse(compare(result, {**changed, "engine_manifest_sha256": "other"},
                                     [case], [case], vary=["model"])[0]["comparable"])
            new_cli = {**result, "cli_sha256": "new-cli"}
            self.assertFalse(compare(result, new_cli, [case], [case])[0]["comparable"])
            self.assertTrue(compare(result, new_cli, [case], [case], vary=["cli"])[0]["comparable"])
            incomplete = {**result, "scoring_environment": {"mido": "1"}}
            self.assertFalse(compare(incomplete, incomplete, [case], [case])[0]["comparable"])


if __name__ == "__main__":
    unittest.main()
