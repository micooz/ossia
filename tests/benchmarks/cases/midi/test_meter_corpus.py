from pathlib import Path
import io
import sys
import unittest

import mido

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

from meter_corpus import Case, SPLITS, panel, validate
from performance_meter import annotations


class CorpusTest(unittest.TestCase):
    def test_snapshots_are_disjoint_and_history_is_only_development(self):
        groups = {split: panel(split) for split in SPLITS}
        self.assertEqual({k: len({x.work for x in v}) for k, v in groups.items()},
                         dict(development=55, validation=34, test=33, controls=17))
        for split in ("validation", "test"):
            self.assertEqual({r.panel for r in groups[split]}, {"asap", "pop909"})
        self.assertEqual(sum(c.panel.startswith("legacy") for c in groups["development"]), 41)

    def test_edition_and_content_leaks_rejected(self):
        def row(source, split, value, xml):
            return Case(split, "asap", source, {"input": {"sha256": value * 64},
                                                "reference_visual": {"sha256": xml * 64}})

        base = row("Beethoven/Piano_Sonatas/4-1/a.mid", "development", "a", "b")
        for other in (row("Beethoven/Piano_Sonatas/4-2_no_repeat/b.mid", "test", "c", "d"),
                      row("Other/Etude/7/c.mid", "validation", "c", "b"),
                      row("Other/Etude/7/d.mid", "development", "a", "e")):
            with self.assertRaises(ValueError):
                validate([base, other])

    def test_controls_hide_meter_and_change_only_at_annotated_boundaries(self):
        cases = panel("controls")
        self.assertEqual(len(cases), 34)
        self.assertEqual({r.pickup for r in cases if r.pickup == 0}, {0})
        self.assertTrue(any(r.pickup % 480 for r in cases))
        for case in cases:
            midi = mido.MidiFile(file=io.BytesIO(case.files["input"]["data"]))
            self.assertFalse(any(event.type == "time_signature" for event in midi))
            ref = annotations(case.files["annotations"]["data"].decode().splitlines())
            self.assertTrue(all(t in ref["downbeats"] for t, _, _ in ref["changes"]))
            self.assertGreaterEqual(len(ref["downbeats"]), 12)
