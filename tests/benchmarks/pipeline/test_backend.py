import sys
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'benchmarks/pipeline'))
from backend import start_backend, stop_backend


class BackendTest(unittest.TestCase):
    def test_waits_for_owned_backend_to_exit_after_stop(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            worker = home / 'worker.py'
            worker.write_text('''import pathlib,sys,time
home=pathlib.Path(sys.argv[1])
if sys.argv[-1] == "serve":
 (home / "run").mkdir()
 (home / "run/runtime.json").write_text("{}")
 while not (home / "stop").exists(): time.sleep(.01)
 time.sleep(.1)
 (home / "final-log").write_text("finished")
elif sys.argv[-1] == "stop":
 (home / "stop").touch()
''')
            command = [sys.executable, str(worker), str(home)]
            process = start_backend(command, home, home / 'backend.log', timeout=5)
            stop_backend(process, command, timeout=5)
            self.assertIsNotNone(process.poll())
            self.assertEqual((home / 'final-log').read_text(), 'finished')

    def test_failed_start_is_reported(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            command = [sys.executable, '-c', 'raise SystemExit(7)']
            with self.assertRaisesRegex(RuntimeError, 'exited'):
                start_backend(command, home, home / 'backend.log', timeout=2)

    def test_stop_timeout_reaps_the_owned_backend(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            worker = home / 'worker.py'
            worker.write_text('''import pathlib,sys,time
home=pathlib.Path(sys.argv[1])
if sys.argv[-1] == "serve":
 (home / "run").mkdir()
 (home / "run/runtime.json").write_text("{}")
 time.sleep(30)
''')
            command = [sys.executable, str(worker), str(home)]
            process = start_backend(command, home, home / 'backend.log', timeout=5)
            with self.assertRaisesRegex(RuntimeError, 'did not stop'):
                stop_backend(process, command, timeout=0.2)
            self.assertIsNotNone(process.poll())


if __name__ == '__main__':
    unittest.main()
