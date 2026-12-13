import json
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))

from written_score import Attack, consistency, crossings, digest, main, read_score, score


def music(*bars):
    measures = "".join(f'<measure>{bar}</measure>' for bar in bars)
    return f'<score-partwise><part>{measures}</part></score-partwise>'


DIV = '<attributes><divisions>4</divisions></attributes>'


def note(step, ticks=2, mark="", chord=False, tie=""):
    return (f'<note>{"<chord/>" if chord else ""}<pitch><step>{step}</step><octave>4</octave></pitch>'
            f'<duration>{ticks}</duration>{tie}<notations><articulations>{mark}</articulations></notations></note>')


class WrittenScoreTest(unittest.TestCase):
    def test_partial_runs_keep_failures_but_reject_wrong_capture_identity(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ref = root / "reference.musicxml"
            ref.write_text(music(DIV + note("D", tie='<tie type="stop"/>')))
            midi = root / "in.mid"
            midi.write_bytes(b"input")
            manifest = root / "panel.json"
            files = {role: dict(path=p.name, sha256=digest(p))
                     for role, p in [("input", midi), ("reference_visual", ref)]}
            cases = [dict(id=k, files=files, midiNotation=dict(beatSource="beat-this"))
                     for k in ["unsupported", "probe", "missing"]]
            manifest.write_text(json.dumps(cases))
            captures = root / "captures.json"
            rows = []
            for case in cases[:2]:
                path = root / (case["id"] + ".json")
                path.write_text(case["id"])
                rows.append(dict(id=case["id"], activations_sha256=digest(path), results_sha256="a" * 64))
            rows.append(dict(id="missing", failure="no file"))
            captures.write_text(json.dumps(dict(manifest_sha256=digest(manifest), cases=rows)))
            output = root / "written"
            args = ["written_score.py", "--record-failures", "--captures", str(captures),
                    "--manifest", str(manifest), "--data-dir", tmp, "--probe", str(midi),
                    "--activations", tmp, "--output-dir", str(output)]
            with patch.object(sys, "argv", args), patch("written_score.subprocess.check_output",
                    side_effect=[music(DIV + note("C")).encode(), subprocess.CalledProcessError(2, "probe")]):
                with self.assertRaisesRegex(SystemExit, "3/3"):
                    main()
            result = json.loads((output / "results.json").read_bytes())
            self.assertEqual(result["captures_sha256"], digest(captures))
            a, b, c = result["cases"]
            self.assertEqual(a["desktop_sha256"], "a" * 64)
            self.assertIn("reference", a["failure"])
            self.assertIn("prediction_sha256", a)
            self.assertEqual(b["failure"], "probe exit 2")
            self.assertEqual(c["failure"], "missing activation")
            (root / "unsupported.json").write_text("changed")
            args[-1] = str(root / "stale")
            with patch.object(sys, "argv", args), self.assertRaisesRegex(ValueError, "activation"):
                main()

    def test_timeline_exposes_pulse_scale_without_realigning_attacks(self):
        def key(at):
            return Attack(60, Fraction(at), Fraction(1, 4), False)

        metrics = score([key(2), key(0)], [key(1), key(5)])
        self.assertEqual(metrics["timeline"]["first_onset_delta_quarters"], 1)
        self.assertEqual(metrics["timeline"]["onset_span_ratio"], 2)
        self.assertEqual(metrics["onset"]["matched"], 0)
        for ref, out in (([key(0)], [key(1)]), ([], [key(1)]), ([key(0), key(1)], [])):
            self.assertIsNone(score(ref, out)["timeline"]["onset_span_ratio"])

    def test_triplet_errors_reserve_exact_matches_before_comparing_onsets(self):
        def at(pitch, divisor):
            return Attack(pitch, Fraction(0), Fraction(1, divisor), False)

        eighth = at(60, 2)
        third = at(60, 3)
        shared = at(61, 3)
        reference = [eighth, third, shared, at(62, 4)]
        prediction = [third, third, eighth, shared, at(62, 6), at(63, 3)]
        for order in (prediction, prediction[::-1]):
            stats = score(reference, order)["triplet_spans"]
            self.assertEqual(stats["matched"], 2)
            self.assertEqual(stats["wrong_duration"], 1)
            self.assertEqual(stats["unmatched_onset"], 2)
            self.assertEqual(stats["precision"], 2 / 5)

    def test_rhythm_panel_pairs_distinct_performances_of_the_same_score(self):
        root = Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"
        cases = json.loads((root / "corpus-piano-rhythm.json").read_text())
        works = {}
        inputs = set()
        for case in cases:
            self.assertEqual(case["midiNotation"], {"engine": "ossia", "beatSource": "beat-this"})
            files = case["files"]
            for role in ("input", "annotations", "reference_midi", "reference_visual"):
                self.assertRegex(files[role]["sha256"], r"^[0-9a-f]{64}$")
                self.assertRegex(files[role]["url"], r"/[0-9a-f]{40}/")
            inputs.add(files["input"]["sha256"])
            ref = files["reference_visual"]["sha256"]
            works.setdefault(ref, []).append(files["reference_midi"]["sha256"])
        self.assertEqual(len(inputs), len(cases))
        self.assertEqual(len({c["id"] for c in cases}), len(cases))
        self.assertGreaterEqual(len(works), 4)
        for references in works.values():
            self.assertGreaterEqual(len(references), 2)
            self.assertEqual(len(set(references)), 1)

    def test_detached_chord_counts_written_duration_and_articulation_separately(self):
        ref = read_score(music(DIV + note("C", mark="<staccato/>") + note("E", chord=True)))
        plain = read_score(music(DIV + note("C") + note("E", chord=True)))
        short = read_score(music(DIV + note("C", 1, "<staccato/>") + note("E", 1, chord=True)))
        self.assertEqual(score(ref, plain)["duration"]["f1"], 1)
        self.assertEqual(score(ref, plain)["detached"]["reference"], 2)
        self.assertEqual(score(ref, plain)["detached"]["f1"], 0)
        self.assertEqual(score(ref, short)["duration"]["f1"], 0)
        self.assertEqual(score(ref, short)["detached"]["f1"], 1)
        self.assertIsNone(score(plain, plain)["detached"]["f1"])

    def test_detached_precision_and_recall_show_false_marks_and_omissions(self):
        dot = "<staccato/>"
        ref = read_score(music(DIV + note("C", mark=dot) + note("D", mark=dot) + note("E", mark=dot)))
        out = read_score(music(DIV + note("C", mark=dot) + note("F", mark=dot)))
        plain = read_score(music(DIV + note("C")))
        metrics = score(ref, out)["detached"]
        self.assertEqual(metrics["precision"], 1 / 2)
        self.assertEqual(metrics["recall"], 1 / 3)
        self.assertIsNone(score(ref, plain)["detached"]["precision"])
        self.assertEqual(score(ref, plain)["detached"]["recall"], 0)
        self.assertIsNone(score(plain, out)["detached"]["recall"])
        self.assertEqual(score(plain, out)["detached"]["precision"], 0)

    def test_pickup_repeated_with_first_and_second_endings(self):
        first = '<barline location="left"><ending number="1" type="start"/></barline>'
        stop = '<barline><ending number="1" type="stop"/><repeat direction="backward"/></barline>'
        second = '<barline location="left"><ending number="2" type="start"/></barline>'
        end = '<barline><ending number="2" type="discontinue"/></barline>'
        notes = read_score(music(DIV + note("C", 1), first + note("D") + stop, second + note("E") + end))
        self.assertEqual([(n.pitch, n.start) for n in notes], [(60, 0), (62, .25), (60, .75), (64, 1)])

    def test_ties_chords_and_polyphony_use_exact_quarters(self):
        bar = (DIV + note("C", 4, tie='<tie type="start"/>') + '<backup><duration>4</duration></backup>'
               '<note><grace/><pitch><step>D</step><octave>4</octave></pitch></note>'
               '<forward><duration>1</duration></forward>' + note("E"))
        continuation = '<attributes><divisions>3</divisions></attributes>' + note("C", 1, tie='<tie type="stop"/>')
        notes = read_score(music(bar, continuation))
        self.assertEqual([(n.pitch, n.start, n.duration) for n in notes], [(60, 0, Fraction(4, 3)), (64, .25, .5)])

    def test_cross_voice_tie_can_precede_its_start_in_document_order(self):
        first = note("G", 2, tie='<tie type="start"/>').replace("<pitch>", "<voice>2</voice><pitch>")
        last = note("G", 2, tie='<tie type="stop"/>')
        bar = DIV + '<forward><duration>2</duration></forward>' + last + '<backup><duration>4</duration></backup>' + first
        notes = read_score(music(bar))
        self.assertEqual([(n.pitch, n.start, n.duration) for n in notes], [(67, 0, 1)])

    def test_repeated_section_does_not_repeat_the_introduction(self):
        start = '<barline location="left"><repeat direction="forward"/></barline>'
        stop = '<barline><repeat direction="backward"/></barline>'
        notes = read_score(music(DIV + note("C"), start + note("D"), note("E") + stop))
        self.assertEqual([n.pitch for n in notes], [60, 62, 64, 62, 64])

    def test_staff_matches_require_the_right_attack_and_staff_but_ignore_voice_numbers(self):
        bass = note("C").replace("</note>", "<staff>2</staff></note>")
        upper = note("E")
        ref = read_score(music(DIV + bass + upper))
        wrong = read_score(music(DIV + note("C") + upper))
        renamed = read_score(music(DIV + bass.replace("<staff>", "<voice>8</voice><staff>") + upper))
        self.assertEqual(score(ref, wrong)["onset"]["matched"], 2)
        self.assertEqual(score(ref, wrong)["staff_onset"]["matched"], 1)
        self.assertEqual(score(ref, renamed)["staff_onset"]["matched"], 2)
        self.assertIsNone(score(wrong, ref)["staff_onset"]["f1"])

    def test_crossings_require_continuous_voice_and_exact_attacks(self):
        below = note("B").replace("<octave>4", "<octave>3")
        above = note("D")
        ref = read_score(music(DIV + below + above))
        split = read_score(music(DIV + below + above.replace("</note>", "<voice>3</voice></note>")))
        other = read_score(music(DIV + below + above.replace("</note>", "<staff>2</staff></note>")))
        self.assertEqual(crossings(ref, ref), dict(reference=1, common_onsets=1,
                                                   same_staff=1, same_voice=1, connected=1))
        self.assertEqual(crossings(ref, split)["same_voice"], 0)
        self.assertEqual(crossings(ref, other)["same_staff"], 0)
        self.assertEqual(crossings(ref, ref + ref[:1])["common_onsets"], 0)
        short = read_score(music(DIV + below + above))
        short[0].duration /= 2
        self.assertEqual(crossings(ref, short)["same_voice"], 1)
        self.assertEqual(crossings(ref, short)["connected"], 0)
        self.assertEqual(crossings(short, ref)["reference"], 0)

    def test_crossings_exclude_chords_unisons_and_independent_parts(self):
        below = note("B").replace("<octave>4", "<octave>3")
        for first in (below + note("F", chord=True), below + below.replace("<pitch>", "<chord/><pitch>"),
                      below.replace("</note>", "<voice>4</voice></note>")):
            ref = read_score(music(DIV + first + note("D")))
            self.assertEqual(crossings(ref, ref)["reference"], 0)

    def test_moved_note_is_not_aligned_to_the_reference(self):
        ref = read_score(music(DIV + note("E")))
        out = read_score(music(DIV + '<note><rest/><duration>1</duration></note>' + note("E")))
        self.assertEqual(score(ref, out)["onset"]["matched"], 0)

    def test_duplicate_unisons_cannot_reuse_a_match(self):
        one = read_score(music(DIV + note("C")))
        self.assertEqual(score(one + one, one)["duration"]["f1"], 2 / 3)

    def test_triplet_span_metric_requires_exact_pitch_onset_and_length(self):
        triplets = [Attack(60, Fraction(i, 3), Fraction(1, 3), False) for i in range(3)]
        shifted = Attack(60, Fraction(1, 4), Fraction(1, 3), False)
        shorter = Attack(60, Fraction(2, 3), Fraction(1, 6), False)
        straight = Attack(60, Fraction(1), Fraction(1, 4), False)
        values = score(triplets + [straight], [triplets[0], shifted, shorter, straight])
        self.assertEqual(values["triplet_spans"]["reference"], 3)
        self.assertEqual(values["triplet_spans"]["output"], 3)
        self.assertEqual(values["triplet_spans"]["matched"], 1)
        self.assertEqual(values["duration"]["matched"], 2)

    def test_both_takes_must_keep_the_whole_triplet_run_connected(self):
        ref = [Attack(62 + i, Fraction(i, 3), Fraction(1, 3), False) for i in range(9)]
        renamed = [Attack(n.pitch, n.start, n.duration, False, "2", "7") for n in ref]
        other = renamed.copy()
        other[-1] = Attack(70, Fraction(8, 3), Fraction(1, 3), False, "2", "8")
        result = consistency(ref, renamed, other)
        self.assertEqual(result["triplet_runs"], dict(reference=2, both_correct=1, one_correct=1))
        self.assertEqual(result["triplet_groups"]["both_correct"], 2)
        self.assertEqual(result, consistency(ref, other, renamed))
        broken = consistency(ref, renamed[:-1], renamed + [renamed[3]])
        self.assertEqual(broken["triplet_runs"]["both_correct"], 0)
        self.assertEqual(broken["triplet_runs"]["one_correct"], 1)

    def test_triplet_runs_exclude_ambiguous_reference_attacks_and_straight_notes(self):
        for step in [Fraction(1, 6), Fraction(1, 12)]:
            ref = [Attack(65, i * step, step, False) for i in range(6)]
            self.assertEqual(consistency(ref, ref, ref)["triplet_runs"]["reference"], 1)
            for extra in [ref[0], Attack(71, Fraction(0), step, False),
                          Attack(65, Fraction(0), step, False, "2")]:
                self.assertEqual(consistency(ref + [extra], ref, ref)["triplet_runs"]["reference"], 0)
        straight = [Attack(67, Fraction(i, 4), Fraction(1, 4), False) for i in range(6)]
        self.assertEqual(consistency(straight, straight, straight)["triplet_groups"]["reference"], 0)

    def test_same_wrong_duration_and_missing_attacks_do_not_count_as_correct(self):
        def attacks(lengths):
            return [Attack(60, Fraction(i), Fraction(n, 4), False)
                    for i, n in enumerate(lengths) if n]

        ref = attacks([1] * 5)
        a = attacks([1, 2, 2, 1, 0])
        b = attacks([1, 2, 3, 2, 1])
        result = consistency(ref, a, b)
        self.assertEqual(result, consistency(ref, b, a))
        row = result["all"]
        self.assertEqual(row["reference"], 5)
        self.assertEqual(row["common_onsets"], 4)
        self.assertEqual(row["both_correct"], 1)
        self.assertEqual(row["same_wrong"], 1)
        self.assertEqual(row["one_correct"], 1)
        self.assertEqual(row["different_wrong"], 1)
        self.assertEqual(row["joint_recall"], 0.2)
        self.assertEqual(row["agreement"], 0.5)
        self.assertIsNone(result["thirds"]["agreement"])

    def test_consistency_separates_nonbinary_positions_and_ambiguous_unisons(self):
        ref = [Attack(60 + i, Fraction(start), Fraction(duration), False)
               for i, (start, duration) in enumerate([
                   (0, "1/3"), ("1/6", "1/4"), (1, "1/5"), ("1/15", "1/3"),
                   (2, "1/4"), (3, "1/2"), (4, "1/4")])]
        result = consistency(ref + [ref[-1]], ref, ref + [ref[-2]])
        self.assertEqual(result["thirds"]["both_correct"], 2)
        self.assertEqual(result["other"]["both_correct"], 2)
        self.assertEqual(result["binary"]["both_correct"], 1)
        self.assertEqual(result["all"]["reference"], 6)
        self.assertEqual(result["all"]["common_onsets"], 5)
        self.assertEqual(result["ambiguous_reference_notes"], 2)

    def test_invalid_ties_or_unsupported_navigation_are_not_scored(self):
        for bar in (note("C", tie='<tie type="start"/>'), note("D", tie='<tie type="stop"/>'),
                    '<backup><duration>2</duration></backup>' + note("E"),
                    note("C") + '<barline><repeat direction="backward" times="3"/></barline>',
                    note("C") + '<direction><sound dacapo="yes"/></direction>'):
            with self.assertRaises(ValueError):
                read_score(music(DIV + bar))


if __name__ == "__main__":
    unittest.main()
