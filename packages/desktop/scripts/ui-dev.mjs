import { execFileSync } from 'node:child_process';
// Tauri's `beforeDevCommand`: make the SPA assets exist, then serve them with HMR.
//
// Both halves are needed. tauri-codegen embeds `frontendDist` at compile time, so a fresh clone with
// no UI build fails to build the shell even in dev; and the dev server has to stay in the
// foreground so `tauri dev` waits on devUrl. Run Vite from the desktop package for both modes.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { prepareTauriAssets } from './prepare-tauri.mjs';

const UI = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ROOT = path.resolve(UI, '../..');
const windows = process.platform === 'win32';
const vite = path.join(UI, 'node_modules/.bin', windows ? 'vite.cmd' : 'vite');
const args = process.argv.slice(2);

execFileSync('pnpm', ['run', 'generate:types'], { cwd: ROOT, stdio: 'inherit', shell: windows });

if (args[0] === 'build') {
  execFileSync(vite, ['build'], { cwd: UI, stdio: 'inherit', shell: windows });
  prepareTauriAssets();
} else {
  if (
    !fs.existsSync(path.join(UI, 'dist/scores.html')) ||
    !fs.existsSync(path.join(UI, 'dist/main.html'))
  ) {
    process.stderr.write('SPA dist missing -> building it once for tauri-codegen\n');
    execFileSync(vite, ['build'], { cwd: UI, stdio: 'inherit', shell: windows });
  }
  prepareTauriAssets();
  execFileSync(vite, [], { cwd: UI, stdio: 'inherit', shell: windows });
}
