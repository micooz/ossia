import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import unittest

from compare import compare


class CompareTest(unittest.TestCase):
    def run_data(self, service):
        manifest = {key: "same" for key in (
            "cli_sha256", "engine_resources_sha256", "cases_sha256", "sample_catalog_sha256",
            "runner_sha256", "backend_helper_sha256", "scorer_sha256", "pitch_scorer_sha256", "midi_reader_sha256",
            "input_deriver_sha256", "input_mode", "converter", "os", "machine", "python", "mido", "pillow")}
        manifest.update(service=service, model_revision_directory=service, model_sha256={"model": service},
                        tessdata_sha256={}, input_ids=["a"], enhancement_sha256={})
        return manifest, {"requested": 1, "attempted": 1, "cases": [
            {"id": "a", "input_sha256": {"jpg": "abc"}, "derived_input_sha256": "abc", "status": "error"}
        ]}

    def test_failure_is_comparable_when_all_inputs_and_configuration_match(self):
        result = compare({"one": self.run_data("homr"), "two": self.run_data("audiveris")})
        self.assertTrue(result["comparable"])
        self.assertEqual(result["runs"]["two"]["cases"]["a"]["status"], "error")

    def test_changed_input_or_scorer_and_missing_case_are_incompatible(self):
        a, b = self.run_data("homr"), self.run_data("audiveris")
        b[0]["scorer_sha256"] = "other"
        b[1]["cases"][0]["derived_input_sha256"] = "other"
        result = compare({"one": a, "two": b})
        self.assertFalse(result["comparable"])
        self.assertTrue(any("scorer_sha256" in issue for issue in result["issues"]))
        self.assertTrue(any("bytes differ" in issue for issue in result["issues"]))
        b[1]["cases"] = []
        self.assertFalse(compare({"one": a, "two": b})["comparable"])

    def test_missing_or_changed_backend_helper_is_incompatible(self):
        a, b = self.run_data("homr"), self.run_data("audiveris")
        del b[0]["backend_helper_sha256"]
        self.assertFalse(compare({"one": a, "two": b})["comparable"])
        b[0]["backend_helper_sha256"] = "different"
        self.assertFalse(compare({"one": a, "two": b})["comparable"])

    def test_explicit_cli_variation_preserves_other_controls(self):
        a, b = self.run_data("homr"), self.run_data("homr")
        b[0]["cli_sha256"] = "new"
        self.assertFalse(compare({"old": a, "new": b})["comparable"])
        result = compare({"old": a, "new": b}, vary_cli=True)
        self.assertTrue(result["comparable"])
        self.assertEqual(result["changes"][0]["field"], "cli_sha256")
        b[0]["engine_resources_sha256"] = "other"
        self.assertFalse(compare({"old": a, "new": b}, vary_cli=True)["comparable"])


if __name__ == "__main__":
    unittest.main()
