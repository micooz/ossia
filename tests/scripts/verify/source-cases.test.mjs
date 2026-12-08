import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

import { beforeEach, test, vi } from 'vite-plus/test';

import { runSourceCases } from '../../../scripts/verify/source-cases.mjs';

vi.mock('node:child_process', () => ({ execFileSync: vi.fn() }));
vi.mock('node:fs', () => ({ readFileSync: vi.fn() }));
vi.mock('../../../scripts/verify/render-fixture.mjs', () => ({ root: '/repo' }));

const cases = [{ id: 'grace', source: 'grace.ly', measures: 1, events: [['c4', 60, 1]] }];
const report = {
  status: 'complete',
  reasons: [],
  measures: 1,
  events: [{ pitchTokens: ['c4'], pitches: [60], measure: 1, span: { byteStart: 0, byteEnd: 2 } }],
};
beforeEach(() => {
  vi.resetAllMocks();
  vi.spyOn(console, 'log').mockImplementation(() => {});
  readFileSync.mockImplementation((name) =>
    String(name).endsWith('.json') ? JSON.stringify(cases) : Buffer.from('c4'),
  );
  execFileSync.mockImplementation((exe) => (exe === 'cargo' ? '' : JSON.stringify(report)));
});

test('checks explicit pitches, measures and source spans', () => {
  assert.equal(runSourceCases(['grace']), 0);
  assert.equal(execFileSync.mock.calls.length, 2);
});

test('rejects partial source evidence and incorrect spans', () => {
  execFileSync.mockImplementation((exe) =>
    exe === 'cargo'
      ? ''
      : JSON.stringify({
          ...report,
          status: 'partial',
          events: [{ ...report.events[0], span: { byteStart: 1, byteEnd: 2 } }],
        }),
  );
  assert.equal(runSourceCases(['grace']), 1);
});

test('skips unrelated IDs only in the combined suite', () => {
  assert.throws(() => runSourceCases(['other']), /unknown case/);
  assert.equal(runSourceCases(['other'], { ignoreUnknown: true }), 0);
  assert.equal(execFileSync.mock.calls.length, 0);
});
