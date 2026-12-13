import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

from beat_quality import digest
from repair_session import begin, record, summarize


class RepairSessionTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.run = self.root / "desktop"
        self.source = self.run / "case/output.ly"
        self.source.parent.mkdir(parents=True)
        self.source.write_text("initial")
        self.bars = self.root / "bars.json"
        inputs = {"input": "a" * 64, "reference_visual": "b" * 64}
        row = dict(id="case", input_sha256=inputs, prediction_sha256="c" * 64,
                   ordered=dict(reference_bars=5, reference_notes=50))
        self.bars.write_text(json.dumps(dict(cases=[row, dict(row, id="unsupported", failure="tie")])))
        desktop = dict(id="case", status="ok", input_sha256=inputs,
                       midiNotation=dict(engine="ossia", beatSource="beat-this"),
                       artifact_sha256={"output.ly": digest(self.source)})
        (self.run / "results.json").write_text(json.dumps(dict(
            cli_sha256="d" * 64, engine_manifest_sha256="e" * 64,
            musicxml_converter="lilypond", beat_model_sha256={"model": "a" * 64}, cases=[desktop])))
        self.trials = self.root / "trials"
        self.trial = self.trials / "one"

    def start(self, editor="p1", trial=None):
        begin(trial or self.trial, self.bars, self.run, "case", editor, 10)

    def summary(self):
        return summarize(self.bars, [self.run], self.trials)

    def test_pauses_and_independent_acceptance(self):
        self.start()
        self.assertEqual((self.trial / "work.ly").read_text(), "initial")
        record(self.trial, "pause", 20)
        record(self.trial, "resume", 80)
        (self.trial / "work.ly").write_text("corrected")
        record(self.trial, "finish", 100, actions={"duration": 1, "bulk": 2})
        self.assertEqual(self.summary()["states"], {"pending": 1})
        self.assertIsNone(self.summary()["median_seconds_per_bar"])
        with self.assertRaises(ValueError):
            record(self.trial, "accept", 110, reviewer="p1")
        record(self.trial, "accept", 120, reviewer="p2")
        report = self.summary()
        self.assertEqual(report["states"], {"accepted": 1})
        self.assertEqual(report["eligible_cases"], 1)
        self.assertEqual(report["selected_cases"], 2)
        self.assertEqual(report["median_seconds_per_bar"], 6)
        self.assertEqual(report["median_seconds_per_100_notes"], 60)
        self.assertEqual(report["median_actions_per_100_notes"], 6)
        self.assertEqual(report["accepted_actions"], {"duration": 1, "bulk": 2})
        self.assertEqual(self.source.read_text(), "initial")

    def test_rejection_abandonment_and_open_trials_are_visible(self):
        self.start()
        record(self.trial, "finish", 20, actions={"other": 0})
        record(self.trial, "reject", 21, reviewer="q")
        second = self.trials / "two"
        self.start("p2", second)
        record(second, "pause", 25)
        record(second, "abandon", 50)
        self.start("p3", self.trials / "three")
        report = self.summary()
        self.assertEqual(report["states"], {"abandoned": 1, "running": 1, "rejected": 1})
        self.assertEqual(report["abandoned_seconds"], 15)
        self.assertIsNone(report["median_seconds_per_bar"])
        self.assertEqual(report["accepted_cases"], 0)

    def test_invalid_transitions_and_forged_records(self):
        self.start()
        for op, at, args in [("resume", 11, {}), ("pause", 9, {}), ("pause", float("nan"), {}),
                             ("finish", 11, {"actions": {"duration": -1}}),
                             ("finish", 12, {"actions": {"other": True}}),
                             ("finish", 13, {"actions": {}}), ("accept", 14, {"reviewer": "q"})]:
            with self.assertRaises(ValueError):
                record(self.trial, op, at, **args)
        record(self.trial, "finish", 20, actions={"move": 2})
        file = self.trial / "session.json"
        data = json.loads(file.read_bytes())
        data["events"][-1]["at"] = -1
        file.write_text(json.dumps(data))
        with self.assertRaises(ValueError):
            self.summary()

    def test_repeated_or_mixed_trials_and_hash_drift_fail_closed(self):
        self.start()
        other = self.trials / "two"
        self.start(trial=other)
        with self.assertRaises(ValueError):
            self.summary()
        self.source.write_text("changed")
        with self.assertRaises(ValueError):
            self.start("p2", self.trials / "three")

    def test_require_original_report_and_final_work_hash(self):
        self.start()
        record(self.trial, "finish", 30, actions={"pitch": 1})
        (self.trial / "work.ly").write_text("drift")
        with self.assertRaises(ValueError):
            record(self.trial, "accept", 40, reviewer="q")
        with self.assertRaises(ValueError):
            self.summary()

    def test_capture_binds_the_desktop_run_even_for_identical_midi(self):
        panel = json.loads(self.bars.read_bytes())
        panel["cases"][0]["desktop_sha256"] = "0" * 64
        self.bars.write_text(json.dumps(panel))
        with self.assertRaises(ValueError):
            self.start()

    def test_per_case_run_collection_and_empty_cohort(self):
        self.trials.mkdir()
        self.assertEqual(self.summary()["states"], {})
        self.assertIsNone(self.summary()["median_seconds_per_100_notes"])
        self.start()
        report = summarize(self.bars, [self.root], self.trials)
        self.assertEqual(report["attempted_cases"], 1)
        (self.trial / "work.ly").write_text("initial")
        self.bars.write_text(self.bars.read_text() + "\n")
        with self.assertRaises(ValueError):
            self.summary()


if __name__ == "__main__":
    unittest.main()
