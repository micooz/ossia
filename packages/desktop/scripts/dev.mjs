import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { rustcDevEnvironment } from '../../../scripts/dev/rustc-wrapper.mjs';
import { candidateRoots } from '../../../scripts/engine/engine.mjs';
import { detachedChild, stopProcessTree, windows } from '../../../scripts/shared/process-tree.mjs';
import { registerDevelopmentHandler, windowsHandlerCommand } from './dev-activation.mjs';

const desktop = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const root = path.resolve(desktop, '../..');
const { roots, lock } = candidateRoots(root);
if (process.platform === 'darwin') {
  try {
    registerDevelopmentHandler();
  } catch (error) {
    console.warn('Cannot register ossia-dev links:', error.message);
  }
}
const child = spawn(
  path.join(desktop, 'node_modules/.bin', windows ? 'tauri.cmd' : 'tauri'),
  [
    'dev',
    '--config',
    'src-tauri/tauri.dev.conf.json',
    '--',
    '--',
    '--home',
    path.join(root, '.ossia'),
    '--port',
    '3211',
    '--engine-root',
    roots[0].dir,
    '--docs-root',
    path.join(root, 'vendor/docs/lilypond', lock.version),
    '--static-dir',
    path.join(root, 'packages/ui/dist'),
    '--dev-origin',
    'http://127.0.0.1:5173',
    ...process.argv.slice(2),
  ],
  {
    cwd: desktop,
    stdio: 'inherit',
    shell: windows,
    detached: detachedChild,
    env: windows ? rustcDevEnvironment(root) : process.env,
  },
);
if (windows) {
  const helper = spawn(...windowsHandlerCommand());
  helper.stdout.pipe(process.stdout, { end: false });
  helper.stderr.pipe(process.stderr, { end: false });
  helper.on('error', (error) => console.warn('Cannot register ossia-dev links:', error.message));
  const release = () => helper.stdin.end();
  child.once('exit', release);
  child.once('error', release);
}
let stopping = false;

function stop(signal = 'SIGTERM') {
  if (stopping) return;
  stopping = true;
  stopProcessTree(child, signal);
}

for (const signal of ['SIGINT', 'SIGTERM']) {
  process.on(signal, () => stop(signal));
}
process.on('exit', () => stop());

child.on('error', (error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
  stop();
});
child.on('exit', (code, signal) => {
  if (stopping) return;
  process.exitCode = code ?? (signal ? 1 : 0);
  stop();
});
