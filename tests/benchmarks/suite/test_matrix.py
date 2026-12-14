from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/suite"))
from matrix import select


class MatrixTests(unittest.TestCase):
    def test_nested_assignments(self):
        daily, full = select("daily"), select("full")
        self.assertLess(set(daily), set(full))
        self.assertEqual(Counter(r.route for r in daily), dict(midi=6, omr=6, audio=6))
        self.assertEqual(Counter(r.route for r in full), dict(midi=26, omr=30, audio=46))
        self.assertEqual(len(full), len(set(full)))
        self.assertTrue(all(r.converter == "ossia" for r in daily))
        alternatives = [r for r in full if r.converter == "lilypond"]
        self.assertEqual(Counter(r.route for r in alternatives), dict(omr=2, midi=2, audio=2))
        for r in alternatives:
            self.assertIn(replace(r, converter="ossia", daily=True, panel="standard"), daily)
        self.assertFalse(any(r.model == "dettato" and "urmp" in r.sample for r in full))
        self.assertEqual(len(select("specialist", "piano-validation")), 28)

    def test_duet_tempo_only_runs_piano_routes(self):
        cases = select("specialist", "duet-tempo")
        self.assertEqual(Counter(r.route for r in cases), {"midi": 40, "audio": 8})
        self.assertEqual(len(cases), len(set(cases)))
        self.assertTrue(all(r.timing == "duet" and r.converter == "ossia" for r in cases))
        self.assertFalse(any(r.sample.startswith(("kit-", "ensemble-")) for r in cases))
        self.assertTrue({(r.route, r.sample) for r in select("full") if r.timing == "duet"}
                        <= {(r.route, r.sample) for r in cases})
