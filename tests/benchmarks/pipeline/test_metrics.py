import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

import unittest
from fractions import Fraction as F
from pathlib import Path
from tempfile import TemporaryDirectory

import mido

from metrics import compare_pedal, Note, counts, evaluate, guitar_ledger_estimate, read_midi, playback_origin, read_score_midi


class MetricsTest(unittest.TestCase):
    def test_silent_origin_moves_score_positions_but_keeps_pedal_absolute(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "output.mid"
            midi = mido.MidiFile(ticks_per_beat=384)
            track = midi.add_track()
            track.extend([
                mido.MetaMessage("time_signature", numerator=4, denominator=4),
                mido.MetaMessage("time_signature", numerator=3, denominator=4, time=399),
                mido.Message("control_change", control=64, value=127),
                mido.Message("note_on", note=60, time=96),
                mido.Message("note_off", note=60, time=384),
                mido.MetaMessage("time_signature", numerator=2, denominator=4, time=672),
            ])
            midi.save(path)
            result = read_score_midi(path, r"\new Devnull { \grace { s4*1040/225 } s1 }")
            self.assertEqual(result["notes"], [Note(60, F(1, 4), 1)])
            self.assertEqual(result["time_signatures"], [(0, 3, 4), (3, 2, 4)])
            self.assertEqual(result["pedal"], [(F(399, 384), 0, 127)])

    def test_only_generated_silent_prefix_moves_the_written_clock(self):
        self.assertEqual(playback_origin(r"\new Devnull { \grace { s4*1040/225 } s1 }", 384), 399)
        self.assertEqual(playback_origin(r"\new Staff { \grace { s4*1040/225 } c'1 }", 384), 0)
        self.assertEqual(playback_origin(r"\new Devnull { s4 \grace { s4*1040/225 } }", 384), 0)

    def test_one_to_one_matching_prevents_duplicate_credit(self):
        reference = [Note(60, F(0), F(1)), Note(60, F(1, 16), F(1))]
        output = [Note(60, F(0), F(1))]
        result = counts(reference, output, False)
        self.assertEqual(result["matched"], 1)
        self.assertEqual(result["recall"], 0.5)

    def test_duration_tolerance_is_relative_to_reference(self):
        reference = [Note(60, F(0), F(4))]
        self.assertEqual(counts(reference, [Note(60, F(0), F(13, 4))], True)["matched"], 1)
        self.assertEqual(counts(reference, [Note(60, F(0), F(3))], True)["matched"], 0)

    def test_pitch_and_shift_are_separate_from_raw_score(self):
        reference = [Note(60, F(0), F(1)), Note(62, F(1), F(1))]
        output = [Note(60, F(3), F(1)), Note(62, F(4), F(1))]
        result = evaluate(reference, output)
        self.assertEqual(result["pitch_multiset"]["f1"], 1)
        self.assertEqual(result["onset"]["f1"], 0)
        self.assertEqual(result["first_note_alignment_diagnostic"]["onset"]["f1"], 1)
        self.assertEqual(result["first_note_alignment_diagnostic"]["shift_quarters"], "3")

    def test_zero_length_reference_events_are_counted_and_excluded(self):
        midi = mido.MidiFile(ticks_per_beat=480)
        track = mido.MidiTrack()
        midi.tracks.append(track)
        track.extend([mido.Message("note_on", note=60, velocity=90), mido.Message("note_off", note=60),
                      mido.Message("note_on", note=62, velocity=90), mido.Message("note_off", note=62, time=480)])
        with TemporaryDirectory() as directory:
            path = Path(directory) / "reference.mid"
            midi.save(path)
            result = read_midi(path)
        self.assertEqual(result["zero_duration_notes_excluded"], 1)
        self.assertEqual(result["notes"], [Note(62, F(0), F(1))])

    def test_pulse_level_is_diagnostic_and_does_not_change_raw_score(self):
        reference = [Note(60, F(0), F(1, 2)), Note(62, F(1, 2), F(1, 2))]
        output = [Note(60, F(0), F(1)), Note(62, F(1), F(1))]
        result = evaluate(reference, output)
        self.assertEqual(result["onset"]["matched"], 1)
        self.assertEqual(result["pulse_level_diagnostic"]["1/2"]["onset_and_duration"]["matched"], 2)

    def test_strict_metric_detects_onset_displacement_hidden_by_broad_tolerance(self):
        reference = [Note(60, F(0), F(1))]
        output = [Note(60, F(1, 8), F(1))]
        result = evaluate(reference, output)
        self.assertEqual(result["onset"]["matched"], 1)
        self.assertEqual(result["onset_strict"]["matched"], 0)

    def test_guitar_ledger_estimate_accounts_for_the_octave_clef(self):
        notes = [Note(48, F(0), F(1))]
        ordinary = guitar_ledger_estimate(notes, r'\clef "treble"')
        octave = guitar_ledger_estimate(notes, r'\clef "treble_8"')
        self.assertGreater(ordinary["average_ledger_lines"], octave["average_ledger_lines"])
        self.assertEqual(octave["average_ledger_lines"], 1)


class DrumMetricsTest(unittest.TestCase):
    def test_drum_onsets_are_distinct_from_unison_piano_and_note_releases(self):
        from audio_metrics import read_seconds, evaluate_seconds
        midi = mido.MidiFile(ticks_per_beat=480)
        midi.tracks.append(mido.MidiTrack([
            mido.Message("note_on", note=36, velocity=90),
            mido.Message("note_on", channel=9, note=36, velocity=90),
            mido.Message("note_off", channel=9, note=36),
            mido.Message("note_off", note=36, time=480),
        ]))
        with TemporaryDirectory() as directory:
            path = Path(directory) / "kit.mid"
            midi.save(path)
            notes = read_midi(path)["notes"]
            performance = read_seconds(path)
        result = evaluate(notes, [Note(36, F(0), F(1))])
        self.assertEqual(result["onset"]["matched"], 1)
        self.assertEqual(result["drums"]["exact"]["matched"], 0)
        output = [Note(35, F(1, 20), F(0), drum=True)] * 2
        drums = evaluate_seconds(performance, output)["drums"]
        self.assertEqual(drums["exact"]["matched"], 0)
        self.assertEqual(drums["by_family"]["kick"]["matched"], 1)
        self.assertEqual(drums["family"]["precision"], 0.5)
        late = [Note(36, F(51, 1000), F(0), drum=True)]
        self.assertEqual(evaluate_seconds(performance, late)["drums"]["exact"]["matched"], 0)


class PedalRoundtripTests(unittest.TestCase):
    def test_exact_score_time_channel_value_and_same_tick_order(self):
        def events(ppq, controls):
            with TemporaryDirectory() as root:
                path = Path(root) / "play.mid"
                midi = mido.MidiFile(ticks_per_beat=ppq)
                track = midi.add_track()
                for delta, channel, value in controls:
                    track.append(mido.Message("control_change", control=64, value=value, channel=channel, time=delta))
                midi.save(path)
                return read_midi(path)["pedal"]

        ref = events(480, [(240, 1, 127), (480, 1, 0), (0, 1, 127)])
        self.assertEqual(len(ref), 3)
        self.assertTrue(compare_pedal(ref, events(384, [(192, 1, 127), (384, 1, 0), (0, 1, 127)]))["exact"])
        for controls in ([], [(240, 1, 127)], [(240, 1, 127), (480, 1, 127), (0, 1, 0)],
                         [(240, 1, 126), (480, 1, 0), (0, 1, 127)],
                         [(240, 0, 127), (480, 1, 0), (0, 1, 127)],
                         [(240, 1, 127), (481, 1, 0), (0, 1, 127)]):
            with self.subTest(controls=controls):
                self.assertFalse(compare_pedal(ref, events(480, controls))["exact"])


if __name__ == "__main__":
    unittest.main()
