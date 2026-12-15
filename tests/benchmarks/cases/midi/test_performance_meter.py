import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

from performance_meter import annotations, grid_times, score


class PerformanceMeterTest(unittest.TestCase):
    def test_compound_pulse_and_barline_are_independent(self):
        reference = annotations([f"{i}\t{i}\t" + ("db,12/8" if i % 4 == 0 else "b") for i in range(9)])
        pulse = {"beats": list(range(9)), "downbeats": [0, 4, 8]}
        grid = {"tempos": [[0, 90]], "start_seconds": 0, "pickup_ticks": 0,
                "signatures": [[0, 6, 8]], "last_attack_seconds": 8}
        result = score(reference, {**grid, **dict.fromkeys(("raw", "adaptive", "meter", "guarded"), pulse)})
        self.assertEqual(result["grid"]["beats"]["f1"], 1)
        self.assertEqual(result["grid"]["downbeats"]["extra"], 2)
        self.assertFalse(result["meter_match"])
        grid["signatures"] = [[0, 12, 8]]
        self.assertEqual(grid_times(grid, 8)["downbeats"], [0, 4, 8])

    def test_equal_pulses_can_cover_twice_as_many_written_quarters(self):
        ref = annotations([f"{i} {i} " + ("db,12/16" if i % 4 == 0 else "b") for i in range(13)])
        pulse = {"beats": list(range(13)), "downbeats": [0, 2, 4, 6, 8, 10, 12]}
        grid = {"tempos": [[0, 90]], "start_seconds": 0, "pickup_ticks": 0,
                "signatures": [[0, 6, 8]], "last_attack_seconds": 8}
        result = score(ref, {**grid, **dict.fromkeys(("raw", "adaptive", "meter", "guarded"), pulse)})
        self.assertEqual(result["grid"]["beats"]["f1"], 1)
        self.assertEqual(result["bar_scale"], {"bars": 2, "reference_quarters": 6,
                                               "grid_quarters": 12, "ratio": 2})

    def test_bar_scale_integrates_tempo_across_reference_barlines(self):
        ref = annotations(["0 0 b", "1 1 db,3/4", "3 3 db", "6 6 db"])
        grid = {"tempos": [[0, 120], [1440, 60]], "start_seconds": 0.5, "pickup_ticks": 480,
                "signatures": [[0, 3, 4]], "last_attack_seconds": 6}
        raw = dict.fromkeys(("raw", "adaptive", "meter", "guarded"), ref)
        self.assertEqual(score(ref, {**grid, **raw})["bar_scale"]["ratio"], 1)
        grid["last_attack_seconds"] = 2
        self.assertIsNone(score(ref, {**grid, **raw})["bar_scale"]["ratio"])

    def test_pickup_tempo_and_meter_changes_use_original_seconds(self):
        grid = {"tempos": [[0, 120], [720, 60]], "start_seconds": 1, "pickup_ticks": 480,
                "signatures": [[0, 2, 4], [1440, 6, 8]]}
        self.assertEqual(grid_times(grid, 6), {"beats": [1, 1.5, 2.25, 3.25, 4.75],
                                             "downbeats": [1.5, 3.25]})

    def test_change_position_and_scale_use_each_section(self):
        ref = annotations(["0 0 db,2/2", "1 1 b", "2 2 db,6/16", "2.375 2.375 b", "2.75 2.75 db"])
        grid = dict(start_seconds=0, pickup_ticks=0, tempos=[[0, 120]], last_attack_seconds=2.75,
                    signatures=[[0, 2, 2], [1920, 6, 16]])
        paths = dict.fromkeys(("raw", "meter", "adaptive", "guarded"), ref)
        result = score(ref, {**grid, **paths})
        self.assertTrue(result["meter_match"])
        self.assertEqual(result["bar_scale"]["ratio"], 1)
        self.assertEqual(result["structure"]["longest_run"], 2)
        self.assertEqual(result["grid"]["beats"]["f1"], 1)
        grid["start_seconds"] = 0.1
        result = score(ref, {**grid, **paths})
        self.assertFalse(result["meter_match"])
        self.assertEqual(result["structure"]["longest_run"], 0)
        grid["signatures"][1][0] = 960
        with self.assertRaises(ValueError):
            grid_times(grid, 2.75)

    def test_uncertain_position_retains_timestamp_but_excludes_bar_from_scale(self):
        ref = annotations(["0 0 b", "1 1 db,2/4", "2 2 bR", "3 3 db", "4 4 b", "5 5 db"])
        paths = dict.fromkeys(("raw", "meter", "adaptive", "guarded"), ref)
        grid = dict(start_seconds=0, pickup_ticks=480, tempos=[[0, 60]], last_attack_seconds=5,
                    signatures=[[0, 2, 4]])
        result = score(ref, {**grid, **paths})
        self.assertEqual(result["grid"]["beats"]["matched"], 6)
        self.assertEqual(result["bar_scale"]["bars"], 1)
        self.assertEqual(result["structure"]["first_downbeat_error_seconds"], 0)
        self.assertEqual(result["structure"]["skipped_bars"], 1)
        self.assertEqual(result["structure"]["longest_run"], 1)

    def test_wrong_level_has_extra_barlines_even_with_perfect_beats(self):
        ref = annotations([f"{i} {i} " + ("b" if i % 4 else "db,4/4") for i in range(9)])
        paths = dict.fromkeys(("raw", "meter", "adaptive", "guarded"), ref)
        result = score(ref, dict(start_seconds=0, pickup_ticks=0, tempos=[[0, 60]],
                                 last_attack_seconds=8, signatures=[[0, 2, 4]], **paths))
        self.assertEqual(result["structure"]["longest_run"], 0)
        self.assertEqual(result["structure"]["bar_count_error"], 2)

    def test_rejects_unknown_labels_conflicting_or_unordered_reference(self):
        for lines in (["0 0 x"], ["0 0 b", "0 0 db,4/4"], ["0 0 db,4/4", "1 1 db,3/4"],
                      ["0 0 b"], ["nan nan db,4/4"]):
            with self.assertRaises(ValueError):
                annotations(lines)


if __name__ == "__main__":
    unittest.main()
