import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

from bar_quality import compare, evaluate, edits, summary
from beat_quality import digest
from written_score import read_timeline


def music(*bars):
    header = '<attributes><divisions>3</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
    text = "".join(f'<measure>{header if i == 0 else ""}{bar}</measure>' for i, bar in enumerate(bars))
    return f'<score-partwise><part>{text}</part></score-partwise>'


def note(step, duration=3, other=""):
    return (f'<note><pitch><step>{step}</step><octave>4</octave></pitch>'
            f'<duration>{duration}</duration>{other}</note>')


def rest(duration):
    return f'<note><rest/><duration>{duration}</duration></note>'


def check(ref, out):
    return compare(read_timeline(music(*ref)), read_timeline(music(*out)))


class BarQualityTest(unittest.TestCase):
    def test_pitch_and_rhythm_are_independent_and_thirds_are_exact(self):
        ref = [note("C", 1) * 3]
        row = check(ref, [note("E", 1) * 3])["ordered"]
        self.assertEqual(row["rhythm_f1"], 1)
        self.assertEqual(row["pitch_rhythm_f1"], 0)
        self.assertEqual(row["exact_rhythm_bars"], 1)
        self.assertEqual(row["edits"]["pitch"], 3)
        unequal = check(ref, [note("C", 1) + note("C", 2)])["ordered"]
        self.assertEqual(unequal["rhythm_f1"], 0.4)
        self.assertEqual(unequal["edits"]["duration"], 1)
        self.assertEqual(unequal["edits"]["add"], 1)

    def test_pitch_alignment_cannot_erase_inserted_or_missing_bars(self):
        ref = [note(step) for step in "CDE"]
        out = [ref[0], note("F"), *ref[1:]]
        row = check(ref, out)
        self.assertEqual(row["ordered"]["pitch_rhythm_f1"], 2 / 7)
        for expected, actual, operation in [(ref, out, "remove_bar"), (out, ref, "add_bar")]:
            aligned = check(expected, actual)["aligned"]
            self.assertEqual(aligned["pitch_rhythm_f1"], 6 / 7)
            self.assertEqual(aligned["exact_rhythm_rate"], 3 / 4)
            self.assertEqual(aligned["edits"][operation], 1)
            self.assertEqual(aligned["positions"], 4)
            self.assertEqual(aligned["bars"][1]["matched"], 0)

    def test_weak_upbeat_and_silent_bars_count_without_inflating_note_f1(self):
        ref = [note("C"), rest(12), rest(12), note("G", 12)]
        row = check(ref, [note("C", 6), *ref[1:]])["ordered"]
        self.assertEqual(row["rhythm_f1"], 0.5)
        self.assertEqual(row["mean_bar_rhythm_f1"], 0.5)
        self.assertIsNone(row["bars"][1]["rhythm_f1"])
        self.assertEqual(row["exact_rhythm_rate"], 0.75)
        self.assertEqual(row["length_errors"], 1)
        self.assertEqual(check(ref, ref[0:2] + ref[3:])["aligned"]["exact_rhythm_rate"], 0.75)
        change = '<attributes><time><beats>2</beats><beat-type>2</beat-type></time></attributes>'
        row = check(ref, [ref[0], change + ref[1], *ref[2:]])["ordered"]
        self.assertEqual(row["meter_errors"], 3)
        self.assertEqual(row["exact_rhythm_rate"], 0.25)
        self.assertEqual(row["rhythm_f1"], 1)

    def test_tied_span_counts_once_even_with_backup_chord_and_forward(self):
        first = note("C", 3, '<tie type="start"/>') + note("E", 3, "<chord/>")
        last = (note("C", 3, '<tie type="stop"/>') + '<backup><duration>3</duration></backup>'
                + '<forward><duration>2</duration></forward>' + note("F", 1))
        row = check([first, last], [first, last])["ordered"]
        self.assertEqual(row["reference_notes"], 3)
        self.assertEqual(row["exact_rhythm_rate"], 1)
        self.assertEqual(row["bars"][0]["matched"], 2)
        self.assertEqual(row["bars"][1]["matched"], 1)

    def test_repeats_restore_the_meter_and_divisions_at_the_left_boundary(self):
        start = '<barline><repeat direction="forward"/></barline>'
        end = '<barline><repeat direction="backward"/></barline>'
        attrs = '<attributes><divisions>6</divisions><time><beats>3</beats><beat-type>4</beat-type></time></attributes>'
        row = check([note("C"), start + note("D"), attrs + note("E", 6) + end],
                    [note("C"), note("D"), attrs + note("E", 6),
                     '<attributes><divisions>3</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>'
                     + note("D"), attrs + note("E", 6)])["ordered"]
        self.assertEqual(row["exact_rhythm_rate"], 1)

    def test_reserve_exact_unisons_before_assigning_other_edits(self):
        ref = [(60, 0, 1), (60, 0, 2), (60, 0, 1), (62, 1, 1)]
        out = [(60, 0, 3), (60, 0, 1), (62, 2, 1), (71, 3, 2)]
        self.assertEqual(edits(ref, out), dict(duration=1, add=1, move=1, remove=1))
        self.assertEqual(edits(ref[::-1], out[::-1]), edits(ref, out))

    def test_batch_diagnostics_leave_primary_scores_untouched(self):
        row = check([note("C") + note("D")], [note("C", 6) + note("D", 6)])
        self.assertEqual(row["ordered"]["rhythm_f1"], 0)
        self.assertEqual(row["global"]["half"]["matched"], 2)
        self.assertEqual(row["global"]["half"]["recovered"], 2)
        self.assertEqual(row["global"]["half"]["lost"], 0)
        self.assertEqual(row["global"]["original"]["matched"], 0)
        row = check([note("C")], [rest(3) + note("C")])
        self.assertEqual(row["global"]["shift"]["matched"], 1)
        self.assertEqual(row["ordered"]["edits"]["move"], 1)

    def test_summary_weights_works_instead_of_takes_and_retains_failures(self):
        good = check([note("C")], [note("C")])
        bad = check([note("C")], [note("C", 6)])
        rows = [dict(input_sha256=dict(reference_visual=k), **result)
                for k, result in [("a", good), ("a", good), ("b", bad), ("c", {"failure": "tie"})]]
        report = summary(rows)
        self.assertEqual(report["ordered"]["rhythm_f1"]["mean"], 0.5)
        self.assertEqual(report["scored"], 3)
        self.assertEqual(report["scored_works"], 2)
        self.assertEqual(report["works"], 3)
        self.assertEqual(report["failures"], {"tie": 1})
        self.assertIsNone(summary(rows[-1:])["ordered"]["rhythm_f1"])

    def test_dense_measures_do_not_dominate_the_equal_bar_mean(self):
        row = check([note("C") * 4, note("E")], [note("C") * 4, note("E", 6)])["ordered"]
        self.assertEqual(row["rhythm_f1"], 0.8)
        self.assertEqual(row["mean_bar_rhythm_f1"], 0.5)
        self.assertEqual(row["bars"][1]["reference_meter"], "4/4")
        self.assertEqual(row["bars"][1]["output_length"], "2")

    def test_replay_requires_complete_rows_and_verified_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ref = root / "ref.musicxml"
            ref.write_text(music(note("C")))
            target = root / "case.musicxml"
            target.write_bytes(ref.read_bytes())
            mid = root / "in.mid"
            mid.write_bytes(b"input")
            files = {k: dict(sha256=digest(p), path=p.name)
                     for k, p in [("input", mid), ("reference_visual", ref)]}
            case = dict(id="case", files=files, midiNotation=dict(beatSource="beat-this"))
            manifest = root / "manifest.json"
            manifest.write_text(json.dumps([case]))
            row = dict(id="case", prediction_sha256=digest(target),
                       input_sha256={k: f["sha256"] for k, f in files.items()})
            def run(rows):
                (root / "results.json").write_text(json.dumps(dict(manifest_sha256=digest(manifest), cases=rows)))
                return evaluate(manifest, root, root)
            self.assertEqual(run([row])["summary"]["scored"], 1)
            for rows in ([], [row, row], [dict(row, id="other")]):
                with self.assertRaises(ValueError):
                    run(rows)
            target.write_text(music(note("D")))
            with self.assertRaises(ValueError):
                run([row])
            target.write_bytes(ref.read_bytes())
            mid.write_bytes(b"stale")
            with self.assertRaises(ValueError):
                run([row])


if __name__ == "__main__":
    unittest.main()
