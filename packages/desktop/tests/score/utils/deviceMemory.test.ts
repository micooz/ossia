import { afterEach, expect, test, vi } from 'vite-plus/test';

import { deviceMemory, panAt, readingPosition } from '../../../src/score/utils/deviceMemory.ts';

const names = { tempo: 'tempo', view: 'view', minimap: 'minimap' };
afterEach(() => vi.unstubAllGlobals());

test('a migrated browser keeps its audio, minimap and layout across later library changes', () => {
  const values = new Map<string, string>();
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => values.set(key, value),
  });
  const first = deviceMemory(names, {
    tempo: { rate: 1, volume: 0, volumeBeforeMute: 42, scoreVolume: 37, visual: true },
    view: { layout: 'horizontal', zoom: 75, x: -699, y: 0 },
    minimap: true,
  });
  expect(first.view).toEqual({ layout: 'horizontal', zoom: 75, x: -699, y: 0 });
  const second = deviceMemory(names, {
    tempo: { rate: 0.5, volume: 100, scoreVolume: 100, visual: false },
    view: { layout: 'vertical', zoom: 100, x: 0, y: 0 },
    minimap: false,
  });
  expect(second.tempo).toMatchObject({
    rate: 0.5,
    volume: 0,
    volumeBeforeMute: 42,
    scoreVolume: 37,
    visual: true,
  });
  expect(second.view).toEqual({ layout: 'horizontal', zoom: 75, x: 0, y: 0 });
  expect(second.minimap).toBe(true);
});

test('blocked storage cannot prevent a practice update', () => {
  const blocked = () => {
    throw new Error('blocked');
  };
  vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked });
  const memory = deviceMemory(names, {});
  expect(
    memory.saveTempo({
      rate: 0.75,
      volume: 0,
      visual: true,
      bpm: 80,
      scoreVolume: 50,
      accents: [0, 2],
    }),
  ).toEqual({ rate: 0.75, bpm: 80, accents: [0, 2] });
  expect(memory.saveView({ layout: 'horizontal', zoom: 100, x: -924, y: 0 })).toEqual({
    x: 0,
    y: -1,
  });
});

test('reading positions round trip across orientations and zoom boundaries', () => {
  for (const layout of ['horizontal', 'vertical'] as const) {
    for (const zoom of [1, 25, 75, 100, 400]) {
      const display = { layout, zoom };
      const position = readingPosition({ ...display, x: -637, y: 491.5 });
      const restored = panAt(position, display);
      expect(restored.x).toBeCloseTo(-637);
      expect(restored.y).toBeCloseTo(491.5);
    }
  }
});
