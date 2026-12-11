import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

import json
from pathlib import Path
import tempfile
import unittest

from run import match, midi_events, notation_events
from fixtures import create


class AuditTests(unittest.TestCase):
    def test_matching_is_one_to_one_and_checks_duration(self):
        reference = [(60, 0.0, 1.0), (60, 0.1, 1.0)]
        observed = [(60, 0.0, 1.0), (60, -0.1, 0.25)]
        self.assertEqual(match(reference, observed, False)["matched"], 2)
        self.assertEqual(match(reference, observed, True)["matched"], 1)

    def test_tied_fragments_form_one_attack(self):
        events = [
            ["context", 1, 0, "Voice", "v"],
            ["note", 1, [[0, 1], [0, 1]], [], [[0, 4, [0, 1]], [[1, 4], 2, 0]]],
            ["tied-head", 1, [[0, 1], [0, 1]], [], [[0, 4, [0, 1]]]],
            ["note", 1, [[1, 4], [0, 1]], [], [[0, 4, [0, 1]], [[1, 4], 2, 0]]],
        ]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "events.jsonl"
            path.write_text("\n".join(map(json.dumps, events)))
            self.assertEqual(notation_events(path), [(60, 0.0, 2.0)])

    def test_fixture_contains_timed_pedal_events(self):
        with tempfile.TemporaryDirectory() as directory:
            cases = dict((name, path) for name, path, _ in create(Path(directory)))
            notes, controls = midi_events(cases["piano-pedal"])
            self.assertEqual(len(notes), 3)
            self.assertEqual(controls, [[0.5, 0, 127], [2.5, 0, 0]])

    def test_ties_do_not_merge_same_named_voices(self):
        events = [
            ["context", 1, 0, "Voice", "v"], ["context", 2, 0, "Voice", "v"],
            ["note", 1, [[0, 1], [0, 1]], [], [[0, 4, [0, 1]], [[1, 4], 2, 0]]],
            ["tied-head", 1, [[0, 1], [0, 1]], [], [[0, 4, [0, 1]]]],
            ["note", 2, [[1, 4], [0, 1]], [], [[0, 4, [0, 1]], [[1, 4], 2, 0]]],
        ]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "events.jsonl"
            path.write_text("\n".join(map(json.dumps, events)))
            self.assertEqual(len(notation_events(path)), 2)


if __name__ == "__main__":
    unittest.main()
