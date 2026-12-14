import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

import tempfile
import unittest
from fractions import Fraction
from pathlib import Path

import mido

from audio_metrics import evaluate_pedal, evaluate_pianovam_labels, evaluate_seconds, read_seconds, read_performance
from metrics import Note


class AudioMetricsTest(unittest.TestCase):
    def test_clock_alignment_preserves_raw_errors_and_local_drift(self):
        from audio_metrics import notation_timing

        def line(*times):
            return [Note(60 + i, Fraction(t), Fraction(1, 4)) for i, t in enumerate(times)]

        result = notation_timing(line(2, 3, 4, 5), line(0, 1, 2, 3.25))
        self.assertEqual(result["onset"]["matched"], 0)
        self.assertEqual(result["aligned_onset"]["matched"], 3)
        self.assertEqual(result["offset_seconds"], -2)
        self.assertEqual(result["first_delta_seconds"], -2)
        self.assertEqual(result["span_delta_seconds"], 0.25)
        self.assertNotIn("offset_seconds", notation_timing(line(0, 1), line(0)))
        self.assertNotIn("offset_seconds", notation_timing(line(0), line(1)))

    def test_notation_timing_measures_absolute_seconds_and_relative_span(self):
        from audio_metrics import notation_timing

        def line(*times):
            return [Note(60, Fraction(t), Fraction(1, 4)) for t in times]

        reference = line(0, 1, 2)
        slow = notation_timing(reference, line(0, 2, 4))
        self.assertEqual(slow["span_ratio"], 2)
        self.assertEqual(slow["onset"]["matched"], 2)
        shifted = notation_timing(reference, line(3, 4, 5))
        self.assertEqual(shifted["span_ratio"], 1)
        self.assertEqual(shifted["onset"]["matched"], 0)
        self.assertIsNone(notation_timing(line(0), line(0))["span_ratio"])

    def test_pedal_extension_respects_restrike_channel_threshold_and_clip(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "pedal.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([
                mido.MetaMessage("set_tempo", tempo=1000000, time=0),
                mido.Message("control_change", channel=0, control=64, value=64, time=0),
                mido.Message("note_on", channel=0, note=60, velocity=64, time=0),
                mido.Message("note_on", channel=1, note=64, velocity=64, time=0),
                mido.Message("note_off", channel=0, note=60, time=240),
                mido.Message("note_off", channel=1, note=64, time=0),
                mido.Message("note_on", channel=0, note=60, velocity=64, time=240),
                mido.Message("note_off", channel=0, note=60, time=240),
                mido.Message("control_change", channel=0, control=64, value=63, time=240),
            ])
            midi.save(path)
            parsed = read_performance(path, 1.75)
            keys = sorted((n.pitch, float(n.start), float(n.duration)) for n in parsed["keys"])
            sounds = sorted((n.pitch, float(n.start), float(n.duration)) for n in parsed["pedal_extended"])
            self.assertEqual(keys, [(60, 0.0, 0.5), (60, 1.0, 0.5), (64, 0.0, 0.5)])
            self.assertEqual(sounds, [(60, 0.0, 1.0), (60, 1.0, 0.75), (64, 0.0, 0.5)])
            self.assertEqual(parsed["pedal"]["extended_notes"], 2)
            self.assertEqual(parsed["pedal"]["open_at_boundary_notes"], 1)

    def test_no_pedal_does_not_claim_pedal_extension(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "notes.mid"
            midi = mido.MidiFile()
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([mido.Message("note_on", note=60, velocity=64), mido.Message("note_off", note=60, time=100)])
            midi.save(path)
            parsed = read_performance(path, 1)
            self.assertFalse(parsed["pedal"]["cc64_present"])
            self.assertEqual(parsed["keys"], parsed["pedal_extended"])

    def test_pedal_restrike_at_key_release_does_not_extend_prior_note(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "reattack.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([mido.MetaMessage("set_tempo", tempo=1000000),
                mido.Message("control_change", control=64, value=127),
                mido.Message("note_on", note=60, velocity=64),
                mido.Message("note_off", note=60, time=240),
                mido.Message("note_on", note=60, velocity=64),
                mido.Message("note_off", note=60, time=240),
                mido.Message("control_change", control=64, value=0, time=240)])
            midi.save(path)
            notes = read_performance(path, 2)["pedal_extended"]
            self.assertEqual([float(note.duration) for note in notes], [0.5, 1.0])

    def test_reattack_after_clip_does_not_hide_open_sustain(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "clip.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([mido.MetaMessage("set_tempo", tempo=1000000),
                mido.Message("control_change", control=64, value=127),
                mido.Message("note_on", note=60, velocity=64),
                mido.Message("note_off", note=60, time=240),
                mido.Message("note_on", note=60, velocity=64, time=480),
                mido.Message("note_off", note=60, time=240)])
            midi.save(path)
            result = read_performance(path, 1)
            self.assertEqual(result["pedal"]["open_at_boundary_notes"], 1)

    def test_pedal_score_requires_reference_cc64(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "no-pedal.mid"
            midi = mido.MidiFile()
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([mido.Message("note_on", note=60, velocity=64), mido.Message("note_off", note=60, time=100)])
            midi.save(path)
            self.assertEqual(evaluate_pedal(path, path, 1)["status"], "reference-cc64-unavailable")

    def test_overlapping_same_pitch_is_not_scored_as_unambiguous(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "overlap.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([mido.Message("control_change", control=64, value=127),
                          mido.Message("note_on", note=60, velocity=64),
                          mido.Message("note_on", note=60, velocity=64, time=10),
                          mido.Message("note_off", note=60, time=10),
                          mido.Message("note_off", note=60, time=10)])
            midi.save(path)
            self.assertEqual(evaluate_pedal(path, path, 1)["status"], "ambiguous-overlapping-same-pitch")

    def test_author_labels_require_matching_key_events(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "notes.mid"
            labels = Path(tmp) / "notes.tsv"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([mido.MetaMessage("set_tempo", tempo=1000000),
                          mido.Message("note_on", note=60, velocity=64),
                          mido.Message("note_off", note=60, time=240)])
            midi.save(path)
            labels.write_text("# onset\tkey_offset\tframe_offset\tnote\tvelocity\n0\t0.5\t1\t60\t64\n")
            result = evaluate_pianovam_labels(labels, path, path, 2)
            self.assertEqual(result["status"], "ok")
            self.assertEqual(result["author_frame_output_raw"]["onset_and_duration"]["f1"], 0)
            labels.write_text("# onset\tkey_offset\tframe_offset\tnote\tvelocity\n0\t0.4\t1\t60\t64\n")
            self.assertEqual(evaluate_pianovam_labels(labels, path, path, 2)["status"], "key-labels-mismatch-reference-midi")
    def test_diagnostics_distinguish_missing_extra_and_duration_error(self):
        reference = [Note(60, Fraction(0), Fraction(1)), Note(64, Fraction(2), Fraction(1))]
        output = [Note(60, Fraction(1, 100), Fraction(1, 2)), Note(67, Fraction(2), Fraction(1))]
        result = evaluate_seconds(reference, output)
        self.assertEqual(result["onset"]["matched"], 1)
        d = result["diagnostics"]
        self.assertEqual((d["unmatched_reference"], d["unmatched_output"]), (1, 1))
        self.assertEqual(d["possible_pitch_substitution_pairs"], 1)
        self.assertEqual(d["unpaired_reference_after_substitution_candidates"], 0)
        self.assertEqual(d["duration_mismatch_for_onset_matches"], 1)
        self.assertAlmostEqual(d["onset_error_seconds"]["median"], 0.01)
        self.assertAlmostEqual(d["duration_error_seconds"]["median"], -0.5)

    def test_tempo_and_clip_are_in_seconds(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "notes.mid"
            midi = mido.MidiFile(ticks_per_beat=480)
            track = mido.MidiTrack()
            midi.tracks.append(track)
            track.extend([
                mido.MetaMessage("set_tempo", tempo=1000000, time=0),
                mido.Message("note_on", note=60, velocity=64, time=480),
                mido.Message("note_off", note=60, velocity=0, time=480),
            ])
            midi.save(path)
            full = read_seconds(path)
            clipped = read_seconds(path, 1.5)
            self.assertEqual(float(full[0].start), 1.0)
            self.assertEqual(float(clipped[0].duration), 0.5)
            result = evaluate_seconds(full, clipped)
            self.assertEqual(result["onset"]["f1"], 1)
            self.assertEqual(result["onset_and_duration"]["f1"], 0)


if __name__ == "__main__":
    unittest.main()
