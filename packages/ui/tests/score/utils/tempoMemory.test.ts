import { afterEach, expect, test, vi } from 'vite-plus/test';

import { readTempo } from '../../../src/score/utils/tempoMemory.ts';

afterEach(() => vi.unstubAllGlobals());

test.each([undefined, null, '40', -1, 101])(
  'missing or invalid score volume %s preserves existing practice settings',
  (scoreVolume) => {
    const saved = { rate: 0.75, volume: 0, bpm: 83, accents: [0, 2], visual: true };
    vi.stubGlobal('localStorage', { getItem: () => JSON.stringify({ ...saved, scoreVolume }) });
    expect(readTempo('score')).toEqual({ ...saved, scoreVolume: 100 });
  },
);
