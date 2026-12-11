import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

import io
import json
import unittest

import mido

from derive import guitarset_jams


class GuitarSetDerivationTest(unittest.TestCase):
    def test_preserves_simultaneous_notes_on_different_strings(self):
        annotations = [{"namespace": "note_midi", "annotation_metadata": {"data_source": str(i)},
                        "data": []} for i in range(6)]
        for string in (0, 1):
            annotations[string]["data"].append({"time": 0.25, "duration": 0.5, "value": 60.1})
        midi = mido.MidiFile(file=io.BytesIO(guitarset_jams(json.dumps({"annotations": annotations}).encode())))
        notes = [(event.type, event.channel, event.note, event.time)
                 for event in midi if event.type in ("note_on", "note_off")]
        self.assertEqual(notes, [("note_on", 0, 60, 0.25), ("note_on", 1, 60, 0),
                                 ("note_off", 0, 60, 0.5), ("note_off", 1, 60, 0)])

    def test_rejects_incomplete_string_annotations(self):
        with self.assertRaises(ValueError):
            guitarset_jams(b'{"annotations": []}')


if __name__ == "__main__":
    unittest.main()
