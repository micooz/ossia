import json
import sys
import tempfile
import unittest
import wave
from pathlib import Path

import mido
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/suite"))
from dashboard import controls, key
from preview import Preview, source_path, verify_preview
from preview_media import performance, waveform
from samples import digest


class PreviewTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.preview = Preview(self.root, {})

    def test_tempo_velocity_sustain_reattack_and_drum(self):
        path = self.root / "notes.mid"
        midi = mido.MidiFile(ticks_per_beat=480)
        track = midi.add_track()
        track.extend(
            [
                mido.Message("control_change", control=64, value=127),
                mido.Message("note_on", note=60, velocity=110),
                mido.Message("note_on", channel=1, note=60, velocity=45),
                mido.Message("note_on", channel=9, note=42),
                mido.Message("note_off", note=60, time=240),
                mido.Message("note_on", channel=1, note=60, velocity=0),
                mido.MetaMessage("set_tempo", tempo=1000000, time=240),
                mido.Message("note_on", note=60, velocity=70, time=240),
                mido.Message("note_off", note=60, time=120),
                mido.Message("control_change", control=64, value=0, time=360),
            ]
        )
        midi.save(path)
        notes, seconds = performance(path)
        self.assertEqual(seconds, 2)
        self.assertEqual(notes[0], [0, 1, 60, 110, False])
        self.assertEqual(notes[1], [0, 0.25, 60, 45, False])
        self.assertTrue(notes[2][-1])
        self.assertEqual(notes[3], [1, 1, 60, 70, False])

    def test_original_frozen_once_with_waveform_even_on_import_failure(self):
        path = self.root / "原始.wav"
        with wave.open(str(path), "wb") as f:
            f.setparams((1, 2, 8000, 0, "NONE", ""))
            f.writeframes(b"\x00\x80\x00\x00" * 4000)
        peaks, seconds = waveform(path)
        self.assertEqual((max(peaks), seconds), (128, 1))
        row = {"id": "one", "input_sha256": {"input": digest(path)}}
        args = (
            {"kind": "pipeline", "command": ["--data-dir", str(self.root)]},
            self.root,
            row,
            {"files": {"input": {"path": path.name}}},
        )
        one = self.preview.case(*args)
        self.assertEqual(one, self.preview.case(*args))
        self.assertEqual(len(self.preview.files), 2)
        self.assertIn("没有输出", one["issues"][0])
        media = one["media"][0]
        path.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "changed"):
            self.preview.case(*args)
        snapshot = {"preview_files": sorted(self.preview.files)}
        verify_preview(self.root, snapshot)
        (self.root / media["data"]).write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "changed"):
            verify_preview(self.root, snapshot)

    def test_pdf_pages_and_invalid_media(self):
        path = self.root / "scan.pdf"
        image = Image.new("RGB", (60, 80), "white")
        image.save(path, save_all=True, append_images=[Image.new("RGB", (60, 80), "black")])
        item = self.preview.media(path, digest(path))
        self.assertEqual(len(set(item["pages"])), 2)
        self.assertTrue(all((self.root / p).is_file() for p in item["pages"]))
        path.write_bytes(b"wrong")
        self.assertIn("error", self.preview.media(path, digest(path)))

    def test_retained_source_and_pair_identity(self):
        path = self.root / "sources" / "test" / "ossia.ly"
        path.parent.mkdir(parents=True)
        path.write_text("source")
        row = {
            "sha256": "test",
            "converter": "ossia",
            "source_sha256": digest(path),
            "work": "work",
            "controls": {},
            "timing": "midi",
        }
        self.assertEqual(source_path(self.root, row), path)
        other = dict(row, preview={"media": []}, detail="preview/test.js")
        self.assertEqual(key(row), key(other))
        self.assertEqual(controls(row), controls(other))
        path.write_text("changed")
        with self.assertRaisesRegex(ValueError, "changed"):
            source_path(self.root, row)

    def test_recognition_and_derived_input_without_output(self):
        path = self.root / "scan.jpg"
        Image.new("RGB", (10, 20)).save(path)
        folder = self.root / "scan"
        folder.mkdir()
        enhanced = folder / "input-enhanced.png"
        Image.new("RGB", (20, 40)).save(enhanced)
        xml = folder / "recognized.musicxml"
        xml.write_bytes(
            (
                Path(__file__).resolve().parents[2] / "fixtures/musicxml-conversion/expressions.musicxml"
            ).read_bytes()
        )
        row = {
            "id": "scan",
            "input_sha256": {"jpg": digest(path)},
            "recognized_sha256": digest(xml),
            "enhanced_input_sha256": digest(enhanced),
        }
        result = self.preview.case(
            {"kind": "omr", "command": ["--data", str(self.root)]},
            self.root,
            row,
            {"files": {"jpg": path.name}},
        )
        self.assertEqual([m["role"] for m in result["media"]], ["input", "input", "intermediate"])
        self.assertTrue(result["media"][2]["pages"])
        self.assertNotIn(str(self.root), json.dumps(result))
