import { spawnSync } from 'node:child_process';

import { candidateRoots } from '../engine/engine.mjs';
import { regressionInputs } from './lilypond-regression.mjs';
import { root } from './render-fixture.mjs';

const engine = process.env.OSSIA_TEST_LILYPOND_ROOT ?? candidateRoots(root).roots[0].dir;
const [mode, ...filters] = process.argv.slice(2);
if (mode && mode !== '--official') throw new Error(`Unknown MusicXML suite: ${mode}`);
const env = { ...process.env, OSSIA_TEST_LILYPOND_ROOT: engine };
if (mode) env.OSSIA_LILYPOND_REGRESSION = regressionInputs();
const suite = mode ? 'lilypond_regression' : 'native_musicxml';
const test = spawnSync(
  'cargo',
  ['test', '-p', 'ossia-engine', '--test', suite, '--', '--ignored', ...filters],
  {
    cwd: root,
    env,
    stdio: 'inherit',
  },
);
if (test.error) throw test.error;
process.exitCode = test.status ?? 1;
