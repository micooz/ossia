from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/suite"))
from samples import assess, check_split, evidence, fingerprint, load, META


class SampleTests(unittest.TestCase):
    def test_independence_needs_all_stages_dates_and_weight_pins(self):
        proof = dict(
            overlap="post-training-evidence",
            evidence="review",
            first_publication="2026-01-02",
            training_cutoff="2026-01-01",
            publication_evidence="record",
            weight_sha256={"a": "h"},
        )
        policy = {"model": proof}
        self.assertEqual(evidence(policy, {"model": {"a": "h"}}), "verified")
        self.assertEqual(evidence(policy, {"model": {"a": "y"}}), "unknown")
        self.assertEqual(evidence(policy, {"model": {"a": "h"}, "beat": None}), "unknown")
        proof["first_publication"] = "2026-01-01"
        self.assertEqual(evidence(policy, {"model": {"a": "h"}}), "unknown")
        proof["overlap"] = "known-overlap"
        self.assertEqual(evidence(policy, {"model": None}), "known-overlap")

    def test_high_risk_is_specialist_only(self):
        row = dict(
            group="asap",
            trial=dict(model="", mode="performance", timing="duet"),
            files={"input": {"sha256": "x"}},
        )
        policy = load(META / "training.json")
        with self.assertRaises(ValueError):
            assess(row, policy, False)
        self.assertEqual(assess(row, policy, True), "training-risk")
        row["trial"]["timing"] = "beat-this"
        self.assertEqual(assess(row, policy, False), "real-regression")

    def test_split_checks_transposition_tempo_source_and_recording(self):
        def case(s, source, h, base, step):
            events = [dict(start=i * step + 1, duration=step, pitches=[base + i]) for i in range(3)]
            return dict(
                split=s,
                source_groups=[source],
                files={"file": dict(path="a.mid", sha256=h)},
                fingerprint=fingerprint(events),
            )

        a = case("test", "a", "h", 50, 4)
        b = case("development", "b", "x", 65, 12)
        for alternative in (
            b,
            dict(b, fingerprint=None, source_groups=["a"]),
            dict(b, fingerprint=None, files=a["files"]),
        ):
            with self.assertRaises(ValueError):
                check_split([a, alternative])
