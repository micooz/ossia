import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

import json
import tempfile
import unittest
from pathlib import Path

from beat_quality import match, reference_beats


class BeatQualityTest(unittest.TestCase):
    def test_matching_does_not_reuse_or_shift_beats(self):
        result = match([0.0, 1.0, 2.0], [0.03, 1.25, 2.01])
        self.assertEqual((result["matched"], result["missed"], result["extra"]), (2, 1, 1))
        self.assertAlmostEqual(result["f1"], 2 / 3)

    def test_interval_ratio_reports_half_speed_without_adjusting_score(self):
        result = match([0.0, 1.0, 2.0, 3.0, 4.0], [0.0, 2.0, 4.0])
        self.assertEqual(result["matched"], 3)
        self.assertEqual(result["interval_ratio"], 2.0)
        self.assertEqual(result["missed"], 2)

    def test_reads_beat_and_downbeat_positions_and_clips_audio(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "reference.json"
            path.write_text(json.dumps({"annotations": [{"namespace": "beat_position", "data": [
                {"time": 0, "value": {"position": 1}}, {"time": 1, "value": {"position": 2}},
                {"time": 2, "value": {"position": 1}}]}]}))
            self.assertEqual(reference_beats(path, 1.5), ([0.0, 1.0], [0.0]))


if __name__ == "__main__":
    unittest.main()
