import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/report"))

import unittest
from contextlib import redirect_stderr
from io import StringIO
from tempfile import TemporaryDirectory
from unittest.mock import patch

import generate
from generate import paired_scores
from panels import converter_panels, field, midi, piano, sample_key, xml_note_f1


def case(sample, reference, score):
    return {"input_sha256": {"input": sample, "reference_midi": reference}, "f1": score}


class SummaryRootTest(unittest.TestCase):
    def test_missing_local_summaries_leave_existing_report_intact(self):
        with TemporaryDirectory() as directory:
            root = _Path(directory)
            report = root / ".bench" / "report.html"
            report.parent.mkdir()
            report.write_text("previous")
            errors = StringIO()
            with patch.object(generate, "ROOT", root), patch.object(_sys, "argv", ["generate.py"]):
                with redirect_stderr(errors), self.assertRaises(SystemExit) as raised:
                    generate.main()
            self.assertEqual(raised.exception.code, 2)
            self.assertIn(str(root / ".bench" / "summaries"), errors.getvalue())
            self.assertIn("--summary-root", errors.getvalue())
            self.assertEqual(report.read_text(), "previous")


class PairedScoresTest(unittest.TestCase):
    def test_converter_scores_require_matching_intermediate_artifacts(self):
        for kind, reference, artifact in (('omr', 'musicxml', 'recognized_sha256'),
                                           ('audio', 'performance_reference', 'exports_sha256')):
            if kind == 'omr':
                base = {'input_sha256': {'jpg': 'page', reference: 'ref'}, artifact: 'xml', 'status': 'ok'}
            else:
                base = {'input_sha256': {'input': 'wav', reference: 'ref'},
                        'midiNotation': {'engine': 'ossia'}, artifact: {'transcription.mid': 'midi'}, 'status': 'ok'}
            def run(converter, row):
                if kind == 'omr':
                    return {'label': 'route|' + converter, 'provenance': {'converter': converter}, 'cases': [row]}
                return {'label': 'route|' + converter, 'musicxml_converter': converter,
                        'cases': [{**row, 'musicxmlConverter': converter, 'report': {'musicxmlConverter': converter}}]}
            changed = dict(base)
            changed[artifact] = 'other' if kind == 'omr' else {'transcription.mid': 'other'}
            source = f'cases/{kind}/report/converter-routes.json'
            panel = converter_panels({source: {'runs': [run('lilypond', base), run('ossia', changed)]}}.__getitem__, kind)[0]
            a, b = panel.rows.values()
            self.assertNotEqual(panel.key(a[0]), panel.key(b[0]))
            del changed[artifact]
            panel = converter_panels({source: {'runs': [run('lilypond', base), run('ossia', changed)]}}.__getitem__, kind)[0]
            self.assertIsNone(panel.key(panel.rows['Ossia'][0]))

    def test_omr_export_failure_preserves_edit_and_historical_unknown(self):
        from panels import OMR_COVERAGE, Panel
        from history import case_data

        old = {"status": "ok", "document_created": True, "edit_source_roundtrip": True,
               "exports": {"musicxml": {"status": "error"}}}
        new = {**old, "status": "error", "roundtrip": {"status": "not-run"}}
        panel = Panel("OMR", (), {"A": [old], "B": [new]}, lambda _: None, OMR_COVERAGE, (), "")
        html = generate.render_panel(panel, "test", _Path("/tmp"), _Path("/tmp"))
        self.assertEqual(html.count("未测"), 2)
        self.assertEqual(case_data("omr", panel, old, {})["coverage"][-2:], [None, None])
        self.assertEqual(case_data("omr", panel, new, {})["coverage"][-4:], [False, True, False, False])

    def test_zero_note_f1_is_unavailable(self):
        self.assertIsNone(xml_note_f1('onset_match')({'audit': {'source_notes': 0, 'dest_notes': 0, 'onset_match': 0}}))

    def test_report_explains_provenance_and_links_suite_status(self):
        original = generate.SECTIONS
        try:
            generate.SECTIONS = ()
            default = generate.build(_Path('/tmp'), _Path('/tmp'), {}, [])
            scoped = generate.build(_Path('/tmp'), _Path('/tmp'), {}, [], 'status.md')
        finally:
            generate.SECTIONS = original
        self.assertIn('各项可能来自不同运行', default)
        self.assertIn('href="status.md"', scoped)

    def test_compares_the_same_scored_inputs_and_references(self):
        rows = {
            "A": [case("a", "x", 0.8), case("b", "y", 1.0), case("c", "z", 0.3)],
            "B": [case("a", "x", 0.0), case("b", "y", None), case("c", "other", 0.5)],
            "Failed": [case("a", "x", None)],
        }
        scores = list(paired_scores(rows, sample_key("reference_midi"), field("f1")))
        self.assertEqual(scores, [(0.8, 3, 1), (0.0, 2, 1), (None, 0, 0)])

    def test_piano_panel_accepts_archived_summaries_without_expanded_corpus(self):
        old_case = {"group": "human-performance", "midiNotation": {"engine": "duet"}}
        summaries = {
            "cases/midi/report/notation-corpus.json": {"runs": [{"cases": [old_case]}]},
            "cases/midi/report/urmp-performance.json": {"runs": []},
        }
        panel = midi(summaries.__getitem__)[1]
        self.assertEqual(panel.rows, {"DuET": [old_case]})
        self.assertEqual(panel.sources, ("cases/midi/report/notation-corpus.json",))

    def test_reports_missing_pair_without_inventing_a_score(self):
        rows = {"A": [case("a", "x", 0.9)], "B": [case("b", "x", 0.2)]}
        scores = list(paired_scores(rows, sample_key("reference_midi"), field("f1")))
        self.assertEqual(scores, [(None, 1, 0), (None, 1, 0)])

    def test_sampled_audio_pairs_only_clean_and_noise(self):
        def audio(name, reference):
            return {"id": "piece-" + name, "files": {"performance_reference": {"sha256": reference}},
                    "transcription_metrics": {"onset": {"f1": 0.8}}}
        data = {"cases/audio/mobimml-piano/report/maestro-performances.json": {"runs": []},
                "cases/audio/mobimml-piano/report/synthetic.json": {"runs": [{"cases": [audio("audio.wav", "x"),
                    audio("audio-noise.wav", "x"), audio("audio-crop.wav", "y")]}]}}
        panels = piano(data.__getitem__)
        self.assertEqual(len(panels), 3)
        matched = list(paired_scores(panels[1].rows, panels[1].key, field("transcription_metrics.onset.f1")))
        self.assertEqual(matched, [(0.8, 1, 1), (0.8, 1, 1)])
        self.assertEqual(list(panels[2].rows), ["裁剪"])


if __name__ == "__main__":
    unittest.main()
