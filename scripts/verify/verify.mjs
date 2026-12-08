import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { runAuditionCases } from './audition-cases.mjs';
import { runCropCases } from './crop-cases.mjs';
import { runJianpuCases } from './jianpu-cases.mjs';
import { runPlaybackCases } from './playback-cases.mjs';
import { fixtureRenderer, fixtures } from './render-fixture.mjs';
import { runSelectionCases } from './selection-cases.mjs';
import { runSourceCases } from './source-cases.mjs';

/** Run the full verification suite or select playback cases by ID. */
export async function runVerification(ids = [], { jianpu = true } = {}) {
  if (runSourceCases(ids, { ignoreUnknown: true })) return 1;
  if (!ids.length && runCropCases()) return 1;
  if (!ids.length && jianpu) {
    console.log('Verifying Jianpu fixtures');
    const start = performance.now();
    const status = await runJianpuCases();
    console.log(`Jianpu verification: ${((performance.now() - start) / 1000).toFixed(2)}s`);
    if (status) return status;
  }
  const render = fixtureRenderer('all');
  const renders = new Map();
  const renderOnce = (entry) => {
    const filename = path.resolve(fixtures, entry.source);
    if (!renders.has(filename)) renders.set(filename, render(entry));
    return renders.get(filename);
  };

  for (const { name, run } of [
    { name: 'playback', run: runPlaybackCases },
    { name: 'audition', run: runAuditionCases },
    { name: 'selection', run: runSelectionCases },
  ]) {
    console.log(`Verifying ${name} fixtures`);
    const start = performance.now();
    const status = await run(ids, renderOnce);
    console.log(`${name} verification: ${((performance.now() - start) / 1000).toFixed(2)}s`);
    if (status) return status;
  }
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  process.exitCode = await runVerification(
    args.filter((arg) => arg !== '--skip-jianpu'),
    { jianpu: !args.includes('--skip-jianpu') },
  );
}
