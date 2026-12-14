from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/suite"))
from dashboard import aggregate, comparisons, record, render, scores, verify_outputs


class DashboardTests(unittest.TestCase):
    def test_absolute_and_aligned_scores_keep_their_own_denominators(self):
        row = {"notation_timing": {"onset": {"f1": 0}, "aligned_onset": {"f1": 1}},
               "written": {"rhythm_f1": 0.1, "aligned": {"rhythm_f1": 0.75}},
               "grid": {"downbeat": {"f1": 0}, "aligned_downbeat": {"f1": 0.8}}}
        self.assertEqual(scores("midi", row), {
            "演奏起音（秒）": 0, "平移后起音": 1, "书面节奏": 0.1,
            "小节对齐后节奏": 0.75, "小节线": 0, "平移后小节线": 0.8,
        })

    def test_duet_timing_remains_separate_from_end_to_end_playback(self):
        row = {"duet_timing": {"onset": {"f1": 0.8}, "onset_and_duration": {"f1": 0.5}},
               "playback_performance_metrics": {"onset": {"f1": 0.6}}}
        self.assertEqual(scores("audio", row), {"DuET 起音": 0.8, "DuET 起音与时值": 0.5, "播放起音": 0.6})
        self.assertEqual(scores("midi", row)["DuET 起音"], 0.8)
        self.assertNotIn("DuET 起音", scores("midi", {}))
        row["notation_timing"] = row["duet_timing"]
        self.assertEqual(scores("audio", row), {
            "演奏起音（秒）": 0.8, "演奏时值（秒）": 0.5, "播放起音": 0.6,
        })

    def test_pedal_score_only_counts_evaluated_roundtrips(self):
        for route in ("midi", "audio", "omr"):
            self.assertNotIn("踏板往返一致", scores(route, {}))
            for exact in (False, True):
                row = {"pedal_roundtrip": {"exact": exact}}
                if route == "omr":
                    row = {"roundtrip": row}
                self.assertEqual(scores(route, row)["踏板往返一致"], int(exact))

    def test_offline_snapshot_escapes_diagnostics(self):
        html = render({"rows": [{"reason": "</script><script>test()"}]})
        self.assertIn(r"\u003c/script>\u003cscript>test()", html)
        self.assertEqual(html.count("</script>"), 1)

    def setUp(self):
        row = dict(
            id="x",
            input_sha256={"input": "in", "performance_reference": "ref"},
            stage="complete",
            status="ok",
            artifact_sha256={"transcription.mid": "mid"},
        )
        self.row = dict(
            record(dict(route="audio", command=["--converter", "ossia"]), row, dict(modelService="dettato")),
            index=1,
            controls={"model": "sha"},
            scores={"f1": 1},
        )

    def test_controls_and_pairs(self):
        a = self.row
        b = dict(a, index=2, converter="lilypond", scores={"f1": 0.5})
        self.assertEqual(comparisons([a, b], None)[0]["delta"], {"f1": -0.5})
        self.assertFalse(comparisons([a, dict(b, intermediate="different")], None))
        self.assertFalse(comparisons([a], [dict(a, controls={})]))
        self.assertFalse(comparisons([a], [dict(a, references={})]))
        self.assertFalse(comparisons([a, dict(a, mode="select")], None))
        change = comparisons([dict(a, scores={}, ok=False)], [a])[0]
        self.assertTrue(change["failed"])
        self.assertEqual(change["lost"], ["f1"])

    def test_work_weighted_and_unscored(self):
        a = self.row
        report = aggregate([a, a, dict(a, work="other", scores={"f1": 0}), dict(a, ok=False, scores={})])[0]
        self.assertEqual(report["metrics"]["f1"], dict(mean=0.5, median=0.5, n=3, works=2))
        self.assertEqual((report["ok"], report["n"]), (3, 4))

    def test_changed_artifact_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            (path / "output.mid").write_bytes(b"different")
            with self.assertRaises(ValueError):
                verify_outputs(path, {"artifact_sha256": {"output.mid": "bad"}})

    def test_drum_playback_only_counted_once(self):
        result = {"playback_performance_metrics": {"drums": {"family": {"f1": 0.75}}}}
        self.assertEqual(scores("audio", result), {"播放鼓件": 0.75})

    def test_absent_reference_and_zero_score_are_distinct(self):
        self.assertEqual(scores("musicxml", {"audit": {"source_notes": 0, "dest_notes": 0}}), {})
        self.assertEqual(
            scores(
                "musicxml", {"audit": {"source_notes": 2, "dest_notes": 0, "duration_and_onset_match": 0}}
            ),
            {"转换保真": 0},
        )
