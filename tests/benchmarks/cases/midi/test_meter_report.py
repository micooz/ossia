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

    def test_independent_panel_counts_missed_changes_even_if_none_detected(self):
        row = dict(work="piece", source="solo.mid", panel="wjazzd",
                   scores=dict(reference_changes=[[0, 4, 4], [2, 3, 4]],
                               changes=dict(reference=1, matched=0, extra=0, missed=1)),
                   metrics=dict(beat=1, downbeat=0, opening=True, meter=False))
        doc = dict(split="transitions", cases=[row], probe_sha256="a", scorer_sha256={},
                   summary=dict(wjazzd=dict(cases=1, works=1, metrics={})))
        html = render([doc], "Meter")
        self.assertIn("爵士独奏转录", html)
        self.assertIn("<td>1</td><td>1</td><td>0</td><td>0</td><td>1</td>", html)
