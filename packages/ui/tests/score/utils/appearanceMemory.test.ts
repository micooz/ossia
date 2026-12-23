import { afterEach, beforeEach, expect, test, vi } from 'vite-plus/test';

import {
  controlsKey,
  minimapKey,
  readAppearance,
  rememberAppearance,
} from '../../../src/score/utils/appearanceMemory.ts';

const storage = new Map<string, string>();
beforeEach(() => {
  storage.clear();
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => storage.set(key, value),
  });
});
afterEach(() => vi.unstubAllGlobals());

test('controls are visible on first use and each score opens with the minimap closed', () => {
  expect(readAppearance(controlsKey)).toBe(true);
  expect(readAppearance(minimapKey('new'))).toBe(false);
});

test('turning off all controls preserves expansion independently for each score', () => {
  rememberAppearance(minimapKey('a'), true);
  rememberAppearance(minimapKey('b'), false);
  rememberAppearance(controlsKey, false);
  expect(readAppearance(controlsKey)).toBe(false);
  rememberAppearance(controlsKey, true);
  expect(readAppearance(minimapKey('a'))).toBe(true);
  expect(readAppearance(minimapKey('b'))).toBe(false);
});

test('no preference is saved while the document is unknown', () => {
  rememberAppearance(minimapKey(null), true);
  expect(storage.size).toBe(0);
  expect(readAppearance(minimapKey(null))).toBe(false);
});

test('corrupt settings cannot hide all controls or force a minimap open', () => {
  storage.set(controlsKey, 'corrupt');
  storage.set(minimapKey('a')!, '1');
  expect(readAppearance(controlsKey)).toBe(true);
  expect(readAppearance(minimapKey('a'))).toBe(false);
});

test('denied storage keeps both defaults and never prevents toggling', () => {
  const deny = () => {
    throw new Error('storage disabled');
  };
  vi.stubGlobal('localStorage', { getItem: deny, setItem: deny });
  expect(readAppearance(controlsKey)).toBe(true);
  expect(readAppearance(minimapKey('a'))).toBe(false);
  expect(() => rememberAppearance(controlsKey, false)).not.toThrow();
});
