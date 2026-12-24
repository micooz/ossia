"""Run an isolated benchmark backend as an owned process."""
import json
from pathlib import Path
import subprocess
import time


def default_engine():
    vendor = Path(__file__).resolve().parents[2] / 'vendor'
    version = json.loads((vendor / 'ENGINE.lock').read_text(encoding='utf-8'))['version']
    return vendor / 'lilypond' / f'{version}-darwin-arm64'


def terminate(process):
    if process.poll() is None:
        try:
            process.terminate()
        except ProcessLookupError:
            process.wait()
            return
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def start_backend(command, home, log, timeout=120):
    with Path(log).open('w', encoding='utf-8') as stream:
        process = subprocess.Popen([*command, 'serve'], stdout=stream, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + timeout
        while True:
            if process.poll() is not None:
                raise RuntimeError(f'benchmark backend exited during startup: {process.returncode}; see {log}')
            if (Path(home) / 'run/runtime.json').is_file():
                return process
            if time.monotonic() >= deadline:
                raise TimeoutError(f'benchmark backend startup timed out; see {log}')
            time.sleep(0.05)
    except BaseException:
        terminate(process)
        raise


def stop_backend(process, command, timeout=60):
    if process.poll() is None:
        try:
            subprocess.run([*command, 'stop'], capture_output=True, timeout=timeout)
        except (OSError, subprocess.SubprocessError):
            pass
    try:
        code = process.wait(timeout=timeout)
    except subprocess.TimeoutExpired as error:
        terminate(process)
        raise RuntimeError('benchmark backend did not stop') from error
    if code != 0:
        raise RuntimeError(f'benchmark backend exited with status {code}')
