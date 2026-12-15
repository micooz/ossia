from pathlib import Path
from fractions import Fraction
import sys
import json
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

from meter_panel import pop_score, reference_midi, summarize, replay
from meter_corpus import panel, prepare
from written_score import Attack


class PanelTest(unittest.TestCase):
    def test_cache_is_bound_to_inputs_and_split_before_running_probe(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            case = panel("controls")[0]
            prepare([case], root)
            args = SimpleNamespace(output=root / "report.json", cache=root, split="controls",
                                   data_dir=root, probe=root / "no-such-probe")
            meta = args.cache / "captures.json"
            record = dict(split="validation", cases={case.sha: dict(sha256="0" * 64)})
            meta.write_text(json.dumps(record))
            with self.assertRaisesRegex(ValueError, "split"):
                replay(args, [case])
            record["split"] = args.split
            meta.write_text(json.dumps(record))
            (root / (case.sha + ".json")).write_text("{}")
            with self.assertRaisesRegex(ValueError, "activation"):
                replay(args, [case])
            (root / case.sha / "beats.txt").write_text("wrong")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                replay(args, [case])
            self.assertFalse(args.output.exists())

    def test_score_midi_accepts_one_tick_only_on_release(self):
        note = Attack(60, 0, Fraction(1, 2), False)
        short = Attack(60, 0, Fraction(239, 480), False)
        with patch("meter_panel.read_midi", return_value=dict(ppqn=480, notes=[short])):
            self.assertEqual(reference_midi(None, [note]), 1)
            self.assertEqual(reference_midi(None, [note, note]), 2/3)
            note.start = Fraction(1, 480)
            self.assertEqual(reference_midi(None, [note]), 0)
            note.start = 0
            note.duration += Fraction(1, 480)
            self.assertEqual(reference_midi(None, [note]), 0)

    def test_weights_and_exclusions_are_per_metric(self):
        rows = [dict(work="a", metrics=dict(beat=0.5)), dict(work="a", metrics=dict(beat=0.5)),
                dict(work="b", metrics=dict(beat=1, pickup=True)), dict(work="c", failure="unsupported")]
        result = summarize(rows)
        self.assertEqual(result["failures"], 1)
        self.assertEqual(result["metrics"]["beat"], dict(cases=3, works=2, mean=0.75))
        self.assertEqual(result["metrics"]["pickup"], dict(cases=1, works=1, mean=1))

    def test_pop_flags_are_grouping_diagnostics_only(self):
        grid = dict(signatures=[[0, 2, 4]], tempos=[[0, 60]], pickup_ticks=0, start_seconds=0,
                    last_attack_seconds=2)
        rows = ["0 1 1", "1 0 0", "2 1 0"]
        self.assertEqual(pop_score(rows, grid), dict(beat=1, group=1))
        with self.assertRaises(ValueError):
            pop_score(["0 2 0"], grid)
