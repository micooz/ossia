import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { root } from './render-fixture.mjs';

const fixtures = path.join(root, 'tests/fixtures/source-analysis');

/** Check source note pitches and measure assignments against independent cases. */
export function runSourceCases(ids = [], { ignoreUnknown = false } = {}) {
  const cases = JSON.parse(readFileSync(path.join(fixtures, 'cases.json'), 'utf8'));
  if (!ignoreUnknown && ids.some((id) => !cases.some((entry) => entry.id === id)))
    throw new Error('unknown case');
  const selected = cases.filter((entry) => !ids.length || ids.includes(entry.id));
  if (!selected.length) return 0;
  execFileSync('cargo', ['build', '--quiet', '-p', 'ossia-score', '--bin', 'source-fixture'], {
    cwd: root,
    stdio: 'inherit',
  });
  const exe = path.join(
    path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target'),
    'debug',
    process.platform === 'win32' ? 'source-fixture.exe' : 'source-fixture',
  );
  let failed = false;
  for (const entry of selected) {
    try {
      const filename = path.join(fixtures, entry.source);
      const bytes = readFileSync(filename);
      const analysis = JSON.parse(execFileSync(exe, [filename], { cwd: root, encoding: 'utf8' }));
      const actual = analysis.events.map((event) => [
        event.pitchTokens.join(' '),
        ...event.pitches,
        event.measure,
      ]);
      const spansValid = analysis.events.every((event) => {
        const { byteStart, byteEnd } = event.span;
        const text = bytes.subarray(byteStart, byteEnd).toString('utf8');
        if (event.pitchTokens.length === 1) return text === event.pitchTokens[0];
        let position = 0;
        if (!text.startsWith('<') || !text.includes('>')) return false;
        return event.pitchTokens.every((token) => {
          const index = text.indexOf(token, position);
          if (index < 0) return false;
          position = index + token.length;
          return true;
        });
      });
      const issues = [];
      if (analysis.status !== 'complete')
        issues.push({ status: analysis.status, reasons: analysis.reasons });
      if (analysis.measures !== entry.measures)
        issues.push({ expectedMeasures: entry.measures, actualMeasures: analysis.measures });
      if (JSON.stringify(actual) !== JSON.stringify(entry.events))
        issues.push({ expected: entry.events, actual });
      if (!spansValid) issues.push({ error: 'source spans do not address the expected notes' });
      console.log(JSON.stringify({ id: entry.id, events: actual.length, issues }));
      failed ||= issues.length > 0;
    } catch (error) {
      console.error(JSON.stringify({ id: entry.id, error: String(error) }));
      failed = true;
    }
  }
  return Number(failed);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  process.exitCode = runSourceCases(process.argv.slice(2));
