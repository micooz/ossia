import importlib.util
import json
from pathlib import Path
import tempfile
import types
import unittest

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location('benchmark_suite', ROOT / 'benchmarks/suite/run.py')
suite = importlib.util.module_from_spec(spec)
spec.loader.exec_module(suite)


class SuiteTest(unittest.TestCase):
    def test_manifest_covers_dashboard_sources_without_duplicate_tasks(self):
        plan = suite.load_suite(suite.SUITE)
        self.assertGreaterEqual(len(plan['tasks']), 30)
        paths = {summary['path'] for summary in plan['summaries']}
        self.assertIn('cases/omr/report/collabscore-routes.json', paths)
        self.assertIn('cases/audio/muscriptor/report/guitarset.json', paths)
        self.assertIn('cases/musicxml/report/converter-fixtures.json', paths)

    def test_converter_routes_are_paired_with_identical_inputs(self):
        plan = suite.load_suite(suite.SUITE)
        tasks = {task['id']: task for task in plan['tasks']}
        for task in plan['tasks']:
            if task['kind'] not in ('pipeline', 'omr') or task['id'].endswith('-ossia'):
                continue
            other = tasks[task['id'] + '-ossia']
            self.assertEqual(task['cases'], other['cases'])
            self.assertEqual(task.get('selected_cases'), other.get('selected_cases'))
            before, after = list(task['command']), list(other['command'])
            self.assertEqual(before[-2:], ['--converter', 'lilypond'])
            self.assertEqual(after[-2:], ['--converter', 'ossia'])
            self.assertEqual(before[:-2], after[:-2])
        complex_task = tasks['musicxml-complex-time']
        self.assertEqual(len(complex_task['fixtures']), 2)
        self.assertEqual(suite.expected_count(complex_task), 4)

    def test_complex_time_failures_are_measured(self):
        task = next(t for t in suite.load_suite(suite.SUITE)['tasks'] if t['id'] == 'musicxml-complex-time')
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rows = [{'fixture': p.name, 'converter': converter} for p in suite.musicxml_fixtures(task)
                    for converter in ('ossia', 'lilypond')]
            (root / 'report.json').write_text(json.dumps({'cases': rows, 'check_passed': False}))
            (root / 'results.json').write_text('{}')
            self.assertEqual(suite.outcome(task, root, 1, True), ('measured-failures', 4))

    def test_pipeline_tasks_only_require_models_used_by_their_cases(self):
        plan = suite.load_suite(suite.SUITE)
        for task in plan['tasks']:
            if task['kind'] != 'pipeline':
                continue
            path = ROOT / task['cases']
            if not path.exists():
                continue
            cases = json.loads(path.read_text())
            options = [case.get('midiNotation') or {'engine': 'ossia', 'beatSource': 'midi'} for case in cases]
            beat = any(item.get('engine', 'ossia') == 'ossia' and item.get('beatSource', 'midi') in ('auto', 'beat-this') for item in options)
            duet = any(item.get('engine') == 'duet' for item in options)
            self.assertEqual('--beat-model-dir' in task['command'], beat, task['id'])
            self.assertEqual('--duet-model-dir' in task['command'], duet, task['id'])

    def test_failure_is_measured_only_for_the_complete_expected_cohort(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / 'cases.json'
            manifest.write_text(json.dumps([{'id': 'a'}, {'id': 'b'}]))
            task = {'kind': 'pipeline', 'cases': str(manifest)}
            result = root / 'results.json'
            result.write_text(json.dumps({'cases': [{'id': 'a', 'status': 'ok'}]}))
            self.assertEqual(suite.outcome(task, root, 1, True)[0], 'error')
            result.write_text(json.dumps({'cases': [{'id': 'a', 'status': 'ok'}, {'id': 'b', 'status': 'error'}]}))
            self.assertEqual(suite.outcome(task, root, 1, True), ('measured-failures', 2))
            self.assertEqual(suite.outcome(task, root, 1, False)[0], 'error')
            self.assertEqual(suite.outcome(task, root, 137, True)[0], 'error')
            result.write_text(json.dumps({'cases': [{'id': 'a', 'status': 'ok'}, {'id': 'wrong', 'status': 'ok'}]}))
            self.assertEqual(suite.outcome(task, root, 0, True)[0], 'error')

    def test_resume_never_overwrites_an_interrupted_attempt(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / 'cases.json'
            manifest.write_text('[{"id":"one"}]')
            task = {'id': 'test', 'kind': 'pipeline', 'cases': str(manifest), 'command': ['fake', '{output}']}
            interrupted = root / 'tasks/test/attempt-1'
            interrupted.mkdir(parents=True)
            (interrupted / 'keep').write_text('evidence')
            def invoke(command, **kwargs):
                directory = Path(command[-1]); directory.mkdir()
                (directory / 'results.json').write_text('{"cases":[{"id":"one","status":"ok"}]}')
                print('OSSIA_BENCHMARK_FINISHED', file=kwargs['stdout'])
                return types.SimpleNamespace(returncode=0)
            result = suite.execute_task(task, root, {}, {}, invoke=invoke)
            self.assertEqual(result['status'], 'passed')
            self.assertEqual(result['attempt'], 2)
            self.assertEqual((interrupted / 'keep').read_text(), 'evidence')

    def test_missing_dependency_blocks_summary(self):
        with tempfile.TemporaryDirectory() as tmp:
            summary = {'path': 'cases/midi/report/a.json', 'kind': 'pipeline', 'runs': [['a', 'missing']]}
            self.assertEqual(suite.make_summary(summary, {}, Path(tmp), {'python': 'python'}), 'blocked')
            self.assertFalse((Path(tmp) / 'summaries/cases/midi/report/a.json').exists())

    def test_selected_omr_cases_must_all_be_attempted(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / 'cases.json'
            manifest.write_text(json.dumps({'cases': [{'id': 'a'}, {'id': 'b'}, {'id': 'c'}]}))
            task = {'kind': 'omr', 'cases': str(manifest), 'selected_cases': ['a', 'c']}
            result = {'requested': 2, 'attempted': 2, 'cases': [{'id': 'a', 'status': 'ok'},
                                                                  {'id': 'c', 'status': 'ok'}]}
            (root / 'results.json').write_text(json.dumps(result))
            self.assertEqual(suite.outcome(task, root, 0, True)[0], 'error')
            for row in result['cases']:
                row.update(document_created=True, edit_source_roundtrip=True,
                           exports={key: {'sha256': 'hash'} for key in ('ly', 'pdf', 'midi', 'musicxml')},
                           roundtrip={'status': 'ok'})
            (root / 'results.json').write_text(json.dumps(result))
            self.assertEqual(suite.outcome(task, root, 0, True), ('passed', 2))
            row['roundtrip'] = {'status': 'mismatch'}
            (root / 'results.json').write_text(json.dumps(result))
            self.assertEqual(suite.outcome(task, root, 0, True), ('measured-failures', 2))
            del row['roundtrip']
            row['exports']['musicxml'] = {'status': 'error'}
            (root / 'results.json').write_text(json.dumps(result))
            self.assertEqual(suite.outcome(task, root, 0, True), ('measured-failures', 2))
            result['attempted'] = 1
            (root / 'results.json').write_text(json.dumps(result))
            self.assertEqual(suite.outcome(task, root, 0, True)[0], 'error')

    def test_input_state_detects_manifest_and_model_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = root / 'cases.json'
            manifest.write_text('[]')
            model = root / 'models' / 'model.onnx'
            model.parent.mkdir()
            model.write_bytes(b'a')
            engine = root / 'engine'
            engine.mkdir()
            static = root / 'static'
            static.mkdir()
            context = {'models': str(model.parent), 'engine': str(engine), 'static': str(static)}
            plan = {'tasks': [{'kind': 'pipeline', 'cases': str(manifest),
                               'command': ['worker', '--audio-model-dir', '{models}']}]}
            before = suite.input_state(plan, context)
            manifest.write_text('[{"id":"a"}]')
            self.assertNotEqual(before, suite.input_state(plan, context))
            manifest.write_text('[]')
            model.write_bytes(b'bb')
            self.assertNotEqual(before, suite.input_state(plan, context))


if __name__ == '__main__':
    unittest.main()
