import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

import unittest
import importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location("pipeline_run", Path(__file__).resolve().parents[3] / "benchmarks/cases/run.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
wait_for_job = module.wait_for_job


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
