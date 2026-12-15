from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))
from meter_report import coverage, render


class ReportTest(unittest.TestCase):
    def test_incompatible_or_overlapping_runs_are_rejected(self):
        base = dict(split="development", probe_sha256="a", scorer_sha256={"file": "x"},
                    cases=[dict(work="same")])
        for other in (base, dict(base, split="test"), dict(base, split="validation", probe_sha256="b")):
            with self.assertRaises(ValueError):
                render([base, other], "comparison")

    def test_coverage_averages_per_work_and_excludes_failed_replays(self):
        def row(work, hit):
            return dict(work=work, scores=dict(reference_changes=[[0, 4, 4]]),
                        metrics=dict(meter=hit, beat=1, downbeat=0, opening=0))

        table = coverage([row("a", True), row("a", True), row("b", False), dict(failure="missing")])
        self.assertIn("50.00%", table)
        self.assertNotIn("66.67%", table)
