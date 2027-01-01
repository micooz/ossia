#!/usr/bin/env python3
"""Run the pinned local dashboard suite into an isolated, resumable directory."""
import argparse
import hashlib
import json
import importlib.metadata
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'benchmarks/pipeline'))
from backend import default_engine

TERMINAL = {'ok', 'error'}


def digest(path):
    h = hashlib.sha256()
    with Path(path).open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def source_state():
    diff = git('diff', 'HEAD', '--binary')
    names = git('ls-files', '--others', '--exclude-standard', '-z').split(b'\0')
    untracked = {}
    for name in names:
        if not name:
            continue
        path = Path(os.fsdecode(name))
        full = ROOT / path
        if full.is_symlink():
            untracked[str(path)] = {'symlink': os.readlink(full)}
        elif full.is_file():
            untracked[str(path)] = {'sha256': digest(full)}
    return {'commit': git('rev-parse', 'HEAD').decode().strip(),
            'diff_sha256': hashlib.sha256(diff).hexdigest(), 'untracked': untracked}, diff


def input_state(suite, context):
    manifests = set()
    resources = set()
    for task in suite['tasks']:
        if task.get('cases'):
            manifests.add(str((ROOT / task['cases']).resolve()))
        command = resolve_command(task['command'], {**context, 'output': '/unused'})
        for i, arg in enumerate(command):
            if arg == '--catalog':
                manifests.add(str((ROOT / command[i + 1]).resolve()))
            if arg in {'--models', '--tessdata', '--beat-model-dir', '--duet-model-dir',
                       '--audio-model-dir', '--enhance-dir', '--playback-fixture'}:
                resources.add(command[i + 1])
    resources.update([str(Path(context['engine']) / 'resources.json'), context['static']])
    files = {}
    for name in sorted(resources):
        path = Path(name)
        if not path.exists():
            files[name] = None
            continue
        entries = [path, *sorted(p for p in path.rglob('*') if p.is_file() or p.is_symlink())] if path.is_dir() else [path]
        for entry in entries:
            st = entry.lstat()
            files[str(entry)] = [st.st_size, st.st_mtime_ns, st.st_ctime_ns,
                                 os.readlink(entry) if entry.is_symlink() else None]
    versions = {}
    for name in ('mido', 'Pillow', 'packaging'):
        try:
            versions[name] = importlib.metadata.version(name)
        except importlib.metadata.PackageNotFoundError:
            versions[name] = None
    return {'manifests': {p: digest(p) if Path(p).is_file() else None for p in sorted(manifests)},
            'resources': files, 'python': sys.version, 'packages': versions}


def save_untracked(root, source):
    for name, metadata in source['untracked'].items():
        if 'sha256' not in metadata:
            continue
        src = ROOT / name
        dest = root / 'source-untracked' / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dest)
        if digest(dest) != metadata['sha256']:
            raise RuntimeError(f'untracked file changed while capturing it: {name}')


def save_manifests(root, inputs):
    for name, sha256 in inputs['manifests'].items():
        if sha256 is None:
            continue
        dest = root / 'input-manifests' / sha256
        dest.parent.mkdir(parents=True, exist_ok=True)
        if not dest.exists():
            shutil.copyfile(name, dest)
        if digest(dest) != sha256:
            raise RuntimeError(f'manifest changed while capturing it: {name}')


def write_json(path, value):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile('w', encoding='utf-8', dir=path.parent, delete=False) as f:
        temporary = Path(f.name)
        try:
            json.dump(value, f, ensure_ascii=False, indent=2)
            f.write('\n')
        except BaseException:
            temporary.unlink(missing_ok=True)
            raise
    os.replace(temporary, path)


def load_suite(path):
    suite = json.loads(Path(path).read_text())
    if suite.get('version') != 1:
        raise ValueError('unsupported suite version')
    tasks = suite['tasks']
    ids = [task['id'] for task in tasks]
    if len(ids) != len(set(ids)) or any(not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_-]*', x) for x in ids):
        raise ValueError('invalid or duplicate task ID')
    for task in tasks:
        if task['kind'] not in {'pipeline', 'omr', 'musicxml', 'check'} or not task.get('command'):
            raise ValueError(f"invalid task: {task['id']}")
        if task['kind'] != 'pipeline' or not (ROOT / task['cases']).is_file():
            continue
        cases = json.loads((ROOT / task['cases']).read_text())
        options = [case.get('midiNotation') or {'engine': 'ossia', 'beatSource': 'midi'} for case in cases]
        beat = any(item.get('engine', 'ossia') == 'ossia' and item.get('beatSource', 'midi') in ('auto', 'beat-this') for item in options)
        duet = any(item.get('engine') == 'duet' for item in options)
        if ('--beat-model-dir' in task['command']) != beat or ('--duet-model-dir' in task['command']) != duet:
            raise ValueError(f"model arguments do not match cases for {task['id']}")
    paths = set()
    for summary in suite['summaries']:
        path = Path(summary['path'])
        if summary['kind'] not in {'pipeline', 'omr', 'omr-exploratory', 'copy'} or not summary['runs']:
            raise ValueError('invalid summary')
        if path.is_absolute() or '..' in path.parts or str(path) in paths:
            raise ValueError('invalid or duplicate summary path')
        paths.add(str(path))
        if len({run[0] for run in summary['runs']}) != len(summary['runs']):
            raise ValueError('summary has duplicate run labels')
        if not all(run[1] in ids for run in summary['runs']):
            raise ValueError('summary references an unknown task')
    return suite


def expected_count(task):
    if task['kind'] == 'musicxml':
        return 2 * len(musicxml_fixtures(task))
    cases = json.loads((ROOT / task['cases']).read_text())
    cases = cases if isinstance(cases, list) else cases['cases']
    if task.get('selected_cases'):
        cases = [case for case in cases if case['id'] in task['selected_cases']]
        if len(cases) != len(task['selected_cases']):
            raise ValueError('selected cases are missing or duplicated')
    return len(cases)


def musicxml_fixtures(task):
    return ([ROOT / name for name in task['fixtures']] if 'fixtures' in task else
            list((ROOT / 'tests/fixtures/musicxml-conversion').glob('*.musicxml')))


def omr_passed(row):
    """A finished edit alone does not prove export or roundtrip success."""
    if row.get('stage') == 'input':
        raise ValueError('OMR input unavailable')
    if row['status'] == 'error':
        return False
    exports = row['exports']
    if any(exports[fmt].get('status') == 'error' for fmt in ('ly', 'pdf', 'midi', 'musicxml')):
        return False
    return (row['document_created'] and row['edit_source_roundtrip']
            and all(exports[fmt]['sha256'] for fmt in ('ly', 'pdf', 'midi', 'musicxml'))
            and row['roundtrip']['status'] == 'ok')


def outcome(task, directory, returncode, finished=False):
    """Distinguish fully measured failures from interrupted or failed runners."""
    try:
        if task['kind'] == 'check':
            return ('passed', None) if returncode == 0 else ('error', None)
        if not finished:
            return 'error', None
        if task['kind'] == 'musicxml':
            data = json.loads((directory / 'report.json').read_text())
            expected = {(p.name, converter) for p in musicxml_fixtures(task)
                        for converter in ('ossia', 'lilypond')}
            rows = data['cases']
            complete = (len(rows) == expected_count(task)
                        and {(row['fixture'], row['converter']) for row in rows} == expected
                        and (directory / 'results.json').is_file())
            failures = not data['check_passed']
            count = len(data['cases'])
        else:
            data = json.loads((directory / 'results.json').read_text())
            rows = data['cases']
            count = len(rows)
            manifest = json.loads((ROOT / task['cases']).read_text())
            cases = manifest if isinstance(manifest, list) else manifest['cases']
            if task.get('selected_cases'):
                cases = [case for case in cases if case['id'] in task['selected_cases']]
            complete = (count == expected_count(task)
                        and [row['id'] for row in rows] == [case['id'] for case in cases]
                        and all(row.get('status') in TERMINAL for row in rows))
            if any(r.get("stage") in ("input","routing") for r in rows):
                return "error", None
            if task['kind'] == 'omr':
                complete &= data.get('requested') == count and data.get('attempted') == count
                passed = [omr_passed(row) for row in rows]
                failures = not all(passed)
            else:
                failures = any(row['status'] == 'error' for row in rows)
        if complete and (returncode == 0 or (returncode == 1 and failures)):
            return ('measured-failures' if failures else 'passed'), count
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return 'error', None


def resolve_command(command, context):
    return [argument.format_map(context) for argument in command]


def execute_task(task, root, previous, context, invoke=subprocess.run):
    started = time.monotonic()
    attempt = previous.get('attempt', 0) + 1
    directory = root / 'tasks' / task['id'] / f'attempt-{attempt}'
    directory.parent.mkdir(parents=True, exist_ok=True)
    while directory.exists() or (root / 'logs' / f"{task['id']}-{attempt}.log").exists():
        attempt += 1
        directory = directory.parent / f'attempt-{attempt}'
    if task['kind'] == 'musicxml':
        directory.mkdir()
    log = root / 'logs' / f"{task['id']}-{attempt}.log"
    log.parent.mkdir(parents=True, exist_ok=True)
    command = resolve_command(task['command'], {**context, 'output': str(directory)})
    with log.open('w', encoding='utf-8') as stream:
        try:
            result = invoke(command, cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT)
            code = result.returncode
        except OSError as error:
            print(error, file=stream)
            code = -1
    finished = 'OSSIA_BENCHMARK_FINISHED' in log.read_text(encoding='utf-8').splitlines()
    status, count = outcome(task, directory, code, finished)
    result = (log if task['kind'] == 'check' else
              directory / ('report.json' if task['kind'] == 'musicxml' else 'results.json'))
    return {'status': status, 'seconds': round(time.monotonic()-started, 3), 'attempt': attempt, 'returncode': code,
            'cases': count, 'directory': str(directory), 'log': str(log), 'command': command,
            'result_sha256': digest(result) if result.is_file() else None}


def make_summary(summary, tasks, root, context):
    target = root / 'summaries' / summary['path']
    target.parent.mkdir(parents=True, exist_ok=True)
    runs = summary['runs']
    if any(tasks.get(task, {}).get('status') not in {'passed', 'measured-failures'} for _, task in runs):
        return 'blocked'
    if summary['kind'] == 'copy':
        shutil.copyfile(Path(tasks[runs[0][1]]['directory']) / 'report.json', target)
        return 'written'
    scripts = {'omr': 'benchmarks/cases/omr/summarize.py',
               'omr-exploratory': 'benchmarks/cases/omr/summarize_exploratory.py',
               'pipeline': 'benchmarks/pipeline/summarize.py'}
    command = [context['python'], scripts[summary['kind']]]
    for label, task_id in runs:
        task = tasks[task_id]
        command += ['--run', label, task['directory']]
        if summary['kind'] == 'pipeline':
            command[-1] = str(Path(task['directory']) / 'results.json')
            command += [task['cases_manifest']]
    command += ['--output', str(target)]
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    if result.returncode:
        log = root / 'logs' / 'summaries' / (summary['path'] + '.log')
        log.parent.mkdir(parents=True, exist_ok=True)
        log.write_text(result.stderr + result.stdout, encoding='utf-8')
        return 'error'
    return 'written'


def write_status(root, suite, state):
    lines = ['# 本地评测执行状态', '', f"状态：{state['status']}", '',
             f"评测清单：{suite['name']}。{suite['description']}", '',
             '[清单](suite.json) · [完整来源与执行记录](state.json)', '',
             '`measured-failures` 表示样本均已尝试但存在失败。`error` 表示执行或结果不完整。', '',
             '图片转谱要求创建、导出、编辑和 MusicXML 往返全部通过。参考评分单列，未设 F1 通过阈值。', '',
             '| 配置 | 状态 | 样本 | 退出码 | 结果 | 日志 |', '|---|---|---:|---:|---|---|']
    for task in suite['tasks']:
        info = state['tasks'].get(task['id'], {'status': 'not-run'})
        log = Path(info['log']).relative_to(root).as_posix() if info.get('log') else ''
        link = f'[日志]({log})' if log else '—'
        result = Path(info['directory']) / ('report.json' if task['kind'] == 'musicxml' else 'results.json') if info.get('directory') else None
        result_link = f'[结果]({result.relative_to(root).as_posix()})' if result and result.is_file() else '—'
        lines.append(f"| {task['id']} | {info['status']} | {info.get('cases') if info.get('cases') is not None else '—'} | {info.get('returncode', '—')} | {result_link} | {link} |")
    lines += ['', '## 汇总', '']
    for path, status in state.get('summaries', {}).items():
        link = f'[{path}](summaries/{path})' if status == 'written' else path
        log = f' ([日志](logs/summaries/{path}.log))' if status == 'error' else ''
        lines.append(f'- {link}: {status}{log}')
    lines += ['', '## 清单未覆盖', '']
    lines.extend(f'- {item}' for item in suite.get('out_of_scope', []))
    (root / 'status.md').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    write_json(root / 'state.json', state)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--output', type=Path, help='new run directory')
    p.add_argument('--label', help='short description for the local iteration history')
    p.add_argument('--resume', action='store_true', help='retry unfinished tasks in an existing run')
    p.add_argument('--plan', action='store_true', help='list the suite without running it')
    import profiles
    profiles.add_arguments(p)
    p.add_argument('--models', type=Path, default=ROOT / '.ossia/models')
    p.add_argument('--engine', type=Path, default=default_engine())
    p.add_argument('--static', type=Path, default=ROOT / 'packages/desktop/dist')
    p.add_argument('--port', type=int, default=18840)
    args = p.parse_args()
    if args.suite and (args.profile or args.route or args.suite_name):
        p.error('custom --suite cannot be combined with profiles')
    if (args.profile == 'specialist') != bool(args.suite_name):
        p.error('specify --profile specialist together with --suite-name')
    if not args.plan and (args.resume or args.suite) and args.output is None:
        p.error('--output is required for --resume or a custom suite')
    if args.suite and args.label:
        p.error('--label requires a profile')
    if not args.plan and not args.suite:
        import iterations
        iterations.configure(args)
    root = (args.output or ROOT / '.bench/preview').resolve()
    cli = (ROOT / 'target/debug/ossia-desktop').resolve()
    context = {
        'python': sys.executable,
        'models': str(args.models.resolve()),
        'engine': str(args.engine.resolve()),
        'static': str(args.static.resolve()),
        'port': str(args.port),
        'cli': str(cli),
    }
    suite = profiles.prepare(args, root, context, sys.modules[__name__])
    if suite.get('version') == 2:
        for task in suite['tasks']:
            if task['kind'] == 'musicxml':
                task['command'].extend(['--artifacts', '{output}/sources'])
    if args.plan:
        print(json.dumps(suite, ensure_ascii=False, indent=2))
        return 2 if suite.get('inventory', {}).get('missing') else 0
    modern = suite['version'] == 2
    if modern:
        os.umask(0o077)
        if args.route and args.suite_name:
            suite['route'] = args.route
        if args.resume and not args.label:
            args.label = profiles.load(root / 'suite.json').get('label')
        if args.label:
            suite['label'] = args.label
        print(f'Run directory: {root}', flush=True)
    if root.is_relative_to(ROOT) and subprocess.run(['git', 'check-ignore', '-q', str(root)], cwd=ROOT).returncode:
        raise ValueError('run output inside the repository must be Git-ignored')

    def suite_hash():
        if not modern:
            return digest(args.suite)
        return hashlib.sha256(profiles.canonical(suite).encode()).hexdigest()

    if args.resume and modern:
        if json.loads((root/'suite.json').read_text())!=suite:
            raise ValueError('saved execution plan changed')
        profiles.freeze(suite,True)
    if args.resume:
        state = json.loads((root / 'state.json').read_text())
        if not state.get('source'):
            raise ValueError('the build did not finish with a stable source; start a new run')
        current, _ = source_state()
        if (current != state['source'] or digest(cli) != state['cli_sha256']
                or suite_hash() != state['suite_sha256'] or context != state['context']
                or input_state(suite, context) != state['inputs']):
            raise ValueError('source, executable, suite or runtime configuration changed; start a new run')
        for task in suite['tasks']:
            info = state['tasks'].get(task['id'], {})
            if info.get('status') in {'passed', 'measured-failures'}:
                result = (Path(info['log']) if task['kind'] == 'check' else
                          Path(info['directory']) / ('report.json' if task['kind'] == 'musicxml' else 'results.json'))
                if not result.is_file() or digest(result) != info.get('result_sha256'):
                    raise ValueError(f"retained result changed: {task['id']}")
        if state['status'] == 'complete':
            if modern:
                from dashboard import verify_retained
                verify_retained(root, suite, state)
            return 1 if any(t['status'] == 'measured-failures' for t in state['tasks'].values()) else 0
    else:
        root.mkdir(parents=True, exist_ok=False)
        if modern:
            profiles.freeze(suite, False)
        write_json(root / 'suite.json', suite)
        before, _ = source_state()
        (root / 'logs').mkdir()
        print('Building desktop CLI', flush=True)
        with (root / 'logs/build.log').open('w', encoding='utf-8') as log:
            try:
                build_args = ['cargo', 'build', '-p', 'ossia-desktop', '--no-default-features']
                if args.suite_name == 'musicxml-corpus':
                    build_args += ['-p', 'ossia-musicxml2ly']
                if any(t['id'] == 'musicxml-staccato' for t in suite['tasks']):
                    build_args += ['-p', 'ossia-engine', '--bin', 'ossia-desktop', '--bin', 'playback-fixture']
                build = subprocess.run(build_args,
                                       cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
                build_returncode = build.returncode
            except OSError as error:
                print(error, file=log)
                build_returncode = -1
        if build_returncode:
            state = {'version': 1, 'status': 'build-error', 'tasks': {}, 'summaries': {}}
            write_status(root, suite, state)
            print(f"Build failed; see {root / 'logs/build.log'}", file=sys.stderr)
            return 2
        source, diff = source_state()
        if source != before:
            state = {'version': 1, 'status': 'environment-changed', 'tasks': {}, 'summaries': {}}
            write_status(root, suite, state)
            print('Source changed while building; start a new run', file=sys.stderr)
            return 2
        (root / 'source.diff').write_bytes(diff)
        save_untracked(root, source)
        inputs = input_state(suite, context)
        save_manifests(root, inputs)
        state = {'version': 1, 'status': 'running', 'source': source, 'cli_sha256': digest(cli),
                 'suite_sha256': suite_hash(), 'context': context, 'inputs': inputs,
                 'build': {'rustc': subprocess.check_output(['rustc', '-vV'], text=True).strip(),
                           'cargo': subprocess.check_output(['cargo', '--version'], text=True).strip(),
                           'platform': platform.platform(), 'machine': platform.machine()},
                 'tasks': {}, 'summaries': {}}
    started = time.monotonic()
    state['status'] = 'running'
    write_status(root, suite, state)
    current_task = None
    try:
        for task in suite['tasks']:
            previous = state['tasks'].get(task['id'], {})
            if previous.get('status') in {'passed', 'measured-failures'}:
                continue
            current, _ = source_state()
            if (current != state['source'] or digest(cli) != state['cli_sha256']
                    or suite_hash() != state['suite_sha256'] or input_state(suite, context) != state['inputs']):
                state['status'] = 'environment-changed'
                write_status(root, suite, state)
                return 2
            print(f"Running {task['id']}", flush=True)
            current_task = task['id']
            state['tasks'][current_task] = {**previous, 'status': 'running'}
            write_status(root, suite, state)
            info = execute_task(task, root, previous, context)
            if task.get('cases'):
                info['cases_manifest'] = task['cases']
            state['tasks'][task['id']] = info
            current_task = None
            write_status(root, suite, state)
        for summary in suite['summaries']:
            state['summaries'][summary['path']] = make_summary(summary, state['tasks'], root, context)
        complete = all(t.get('status') in {'passed', 'measured-failures'} for t in state['tasks'].values()) and all(v == 'written' for v in state['summaries'].values())
        current, _ = source_state()
        if (current != state['source'] or digest(cli) != state['cli_sha256']
                or suite_hash() != state['suite_sha256'] or input_state(suite, context) != state['inputs']):
            state['status'] = 'environment-changed'
            write_status(root, suite, state)
            return 2
        if complete and modern:
            from dashboard import publish
            history = iterations.history_link(root, suite)
            publish(root, suite, state, args.baseline, history)
            state['wall_seconds'] = round(time.monotonic() - started, 3) if not args.resume else None
            state['published'] = {name: digest(root / name) for name in ('report.html', 'snapshots/complete.json')}
            if (source_state()[0] != state['source'] or digest(cli) != state['cli_sha256']
                    or input_state(suite, context) != state['inputs']):
                (root / 'report.html').unlink(missing_ok=True)
                (root / 'snapshots/complete.json').unlink(missing_ok=True)
                state['status'] = 'environment-changed'
                write_status(root, suite, state)
                return 2
        elif complete:
            command = [sys.executable, 'benchmarks/report/generate.py', '--summary-root', str(root / 'summaries'),
                       '--runs-dir', str(root / 'snapshots'), '--output', str(root / 'report.html'),
                       '--run-status', 'status.md']
            snapshot = root / 'snapshots/complete.json'
            if snapshot.exists():
                sys.path.insert(0, str(ROOT / 'benchmarks/report'))
                from history import read_summaries
                if json.loads(snapshot.read_text())['summaries'] != read_summaries(root / 'summaries'):
                    raise RuntimeError('existing snapshot does not match the retained summaries')
            else:
                command += ['--save-run', 'complete']
            with (root / 'logs/report.log').open('w', encoding='utf-8') as log:
                complete = subprocess.run(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT).returncode == 0
            current, _ = source_state()
            if (current != state['source'] or digest(cli) != state['cli_sha256']
                    or suite_hash() != state['suite_sha256'] or input_state(suite, context) != state['inputs']):
                state['status'] = 'environment-changed'
                (root / 'report.html').unlink(missing_ok=True)
                snapshot.unlink(missing_ok=True)
                write_status(root, suite, state)
                return 2
            if not complete:
                (root / 'report.html').unlink(missing_ok=True)
                snapshot.unlink(missing_ok=True)
        state['status'] = 'complete' if complete else 'incomplete'
        write_status(root, suite, state)
        if not complete:
            return 2
    except BaseException:
        if current_task is not None:
            state['tasks'][current_task]['status'] = 'interrupted'
        state['status'] = 'interrupted'
        write_status(root, suite, state)
        raise
    if modern and root.is_relative_to(iterations.HOME):
        try:
            iterations.register(root)
        except (OSError, KeyError, ValueError, RuntimeError):
            print(f'Run complete. Retry history publication with benchmarks/suite/iterations.py import "{root}"',
                  file=sys.stderr)
            raise
    return 1 if any(t['status'] == 'measured-failures' for t in state['tasks'].values()) else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, RuntimeError, KeyError) as error:
        print(error, file=sys.stderr)
        sys.exit(2)
