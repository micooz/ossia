import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/musicxml"))

import unittest
import tempfile
from pathlib import Path

from run import report_cases, checks_pass, write_report


class ReportTest(unittest.TestCase):
    def test_report_removes_local_paths_and_logs(self):
        row = {"input": "/private/user/score.musicxml", "sha256": "abc", "converter": "ossia",
               "convert_exit": 0, "convert_log": "/private/user/token", "probe_log": "details"}
        self.assertEqual(report_cases([row]), [{"fixture": "score.musicxml", "sha256": "abc",
                                               "converter": "ossia", "convert_exit": 0}])

    def test_missing_audit_fails_checks(self):
        self.assertFalse(checks_pass([{"convert_exit": 0, "probe_exit": 0}]))

    def test_failed_serialization_preserves_existing_report(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "report.json"
            path.write_text("existing")
            with self.assertRaises(TypeError):
                write_report(path, {"bad": object()})
            self.assertEqual(path.read_text(), "existing")


if __name__ == "__main__":
    unittest.main()
