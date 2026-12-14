import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

import unittest
from unittest.mock import patch
import importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location("pipeline_run", Path(__file__).resolve().parents[3] / "benchmarks/cases/run.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
wait_for_job = module.wait_for_job


class PedalRoundtripTest(unittest.TestCase):
    def test_reimports_with_confirmation_and_checks_fresh_midi(self):
        calls = []

        def call(name, args):
            calls.append((name, args.copy()))
            if name == "output":
                return {"state": "done"}
            if "confirmation" not in args:
                report = {"status": "needs-confirmation", "confirmation": "confirm"}
                return {"state": "done", "result": {"report": report}}
            self.assertEqual(args["confirmation"], "confirm")
            self.assertEqual(args["musicxmlConverter"], "ossia")
            return {"state": "done", "result": {"report": {"musicxmlConverter": "ossia"},
                                                "document": {"headVersionId": "fresh"}}}

        target = Path("roundtrip.mid")
        with patch.object(module, "read_midi", return_value={"pedal": []}) as read:
            result = module.pedal_roundtrip(Path("score.musicxml"), target, [(0, 1, 127)],
                                            "ossia", call, lambda job: wait_for_job(job, call, 1))
        read.assert_called_once_with(target)
        self.assertEqual([name for name, _ in calls], ["import", "import", "output"])
        self.assertEqual(calls[-1][1]["source"]["versionId"], "fresh")
        self.assertFalse(result["exact"])
        self.assertIsNone(result["first_difference"]["after"])


class JobTimeoutTest(unittest.TestCase):
    def test_running_job_has_total_deadline(self):
        times = iter([0, 0.5, 1.1])
        calls = []

        def call(name, payload, timeout):
            calls.append((payload["action"], payload["waitMs"], timeout))
            if payload["action"] == "cancel":
                return {"job": {"state": "cancelled"}}
            return {"job": {"state": "running", "jobId": "job"}}

        with self.assertRaisesRegex(TimeoutError, "timed out"):
            wait_for_job({"state": "running", "jobId": "job"}, call, 1, clock=lambda: next(times))
        self.assertEqual(calls, [("get", 500, 0.5), ("cancel", 5000, 10)])

    def test_finished_job_does_not_poll(self):
        result = {"state": "done"}
        self.assertIs(wait_for_job(result, None, 1), result)


if __name__ == "__main__":
    unittest.main()
