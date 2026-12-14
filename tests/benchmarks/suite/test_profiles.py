from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/suite"))
import profiles
import run


class ProfileTests(unittest.TestCase):
    def test_freeze_and_resume(self):
        with TemporaryDirectory() as temp:
            path = Path(temp) / "plan/task.json"
            suite = dict(tasks=[dict(cases=str(path), manifest=[{"id": "a"}], command=[])])
            profiles.freeze(suite, False)
            profiles.freeze(suite, True)
            path.write_text("[]")
            with self.assertRaises(ValueError):
                profiles.freeze(suite, True)

    def test_model_specialists(self):
        context = dict.fromkeys("python cli models port engine static".split(), "/unused")
        for route, count in [("audio", 144), ("omr", 102)]:
            try:
                suite = profiles.compile_suite("specialist", route + "-models", None, Path("unused"))
                inv = profiles.inventory(suite, context, run)
            except FileNotFoundError:
                self.skipTest("generated manifests unavailable")
            self.assertEqual(inv["routes"], {route: count})
            ids = [task["id"] for task in suite["tasks"]]
            self.assertEqual(len(set(ids)), len(ids))
            for task in suite["tasks"]:
                self.assertEqual(profiles.option(task["command"], "--converter"), "ossia")

    def test_duet_real_midi_uses_performance_tracks_without_audio_models(self):
        from matrix import Trial
        from samples import Catalog

        catalog = Catalog(False, synthetic=False)
        recordings = ["Bach_BWV849-02", "kraisler-01"]
        cases = [catalog.resolve(Trial("midi", name, mode="performance", timing="duet"))
                 for name in recordings]
        for case, name in zip(cases, recordings):
            ref = catalog.real(name)["files"]["performance_reference"]
            self.assertEqual(set(case["files"]), {"input"})
            self.assertEqual(case["files"]["input"]["sha256"], ref["sha256"])
            self.assertEqual(case["midiNotation"], {"engine": "duet"})
        task, = profiles.commands(cases, Path("unused"))
        self.assertIn("--duet-model-dir", task["command"])
        self.assertNotIn("--audio-model-dir", task["command"])
        self.assertNotIn("--pedal-reference", task["command"])

    def test_fixed_fixtures_require_no_models_or_data(self):
        suite = profiles.compile_suite("daily", None, "musicxml", Path("unused"))
        context = dict.fromkeys("python cli engine static".split(), "/unused")
        report = profiles.inventory(suite, context, run)
        self.assertEqual(report["routes"], {"musicxml": 18})
        self.assertEqual(report["checks"], 1)

    def test_local_profiles_expand_to_unique_nested_cases(self):
        if not (profiles.DATA / "private/studies-v1/manifest.json").exists():
            self.skipTest("local studies unavailable")
        context = dict.fromkeys("python cli models port engine static".split(), "/unused")
        for name, count in [("daily", 36), ("full", 120)]:
            try:
                suite = profiles.compile_suite(name, None, None, Path("unused"))
            except FileNotFoundError:
                self.skipTest("local corpus unavailable")
            inv = profiles.inventory(suite, context, run)
            self.assertEqual(inv["cases"], count)
            self.assertEqual(sum(inv["cohorts"].values()), count)
            self.assertEqual(inv["checks"], 1)
            self.assertNotIn("training-risk", inv["cohorts"])
            self.assertLessEqual(inv["estimated_seconds"], inv["budget_seconds"])
