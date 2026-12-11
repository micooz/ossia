import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[5] / "benchmarks/cases/audio/muscriptor"))

import unittest

from audit_guitarset import correlation


class AudioAuditTest(unittest.TestCase):
    def test_detects_sample_shift(self):
        original = [((i * 31) % 127) - 63 for i in range(4096)]
        shifted = [0] + original
        self.assertAlmostEqual(correlation(original, shifted, 1), 1.0)
        self.assertLess(correlation(original, shifted, 0), 0.9)

    def test_rejects_silence(self):
        with self.assertRaises(ValueError):
            correlation([0] * 128, [0] * 128, 0)


if __name__ == "__main__":
    unittest.main()
