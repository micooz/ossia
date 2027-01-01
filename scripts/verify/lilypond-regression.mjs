import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { root } from './render-fixture.mjs';

// These inputs can execute Scheme. Check the archive before unpacking it,
// including on cached runs, and never reuse an edited extraction.
export function regressionInputs() {
  const version = '2.26.0';
  const digest = '5116ed0f5c25621fc11942c837f22d73fb4e811f5bf2f2fc2119ab425019ff4d';
  const project = 'https://gitlab.com/lilypond/lilypond';
  const url = `${project}/-/archive/v${version}/lilypond-v${version}.tar.gz?path=input/regression`;
  const base = path.join(root, '.docs', '.cache', 'lilypond-regression');
  mkdirSync(base, { recursive: true });
  const archive = path.join(base, `regression-${version}.tar.gz`);
  const cached = existsSync(archive);
  const data = cached
    ? readFileSync(archive)
    : execFileSync('curl', ['-fsSL', '--retry', '2', url], { maxBuffer: 16 * 1024 * 1024 });
  if (createHash('sha256').update(data).digest('hex') !== digest) {
    throw new Error(`LilyPond regression archive checksum mismatch: ${cached ? archive : url}`);
  }
  if (!cached) writeFileSync(archive, data);
  const dir = mkdtempSync(path.join(base, 'run-'));
  process.once('exit', () => rmSync(dir, { recursive: true, force: true }));
  execFileSync('tar', ['-xzf', '-', '-C', dir], { input: data });
  return path.join(dir, `lilypond-v${version}-input-regression`, 'input', 'regression');
}
