import { expect, test } from '@playwright/test';

import { LruCache } from '../../../src/score/utils/cache.ts';

test('the LRU evicts the least recently accessed entry by size and count', () => {
  const cache = new LruCache<string, number>(3, 10, (bytes) => bytes);
  cache.set('c', 5);
  cache.set('d', 4);
  expect(cache.get('c')).toBe(5);
  cache.set('e', 2);
  expect(cache.get('d')).toBeUndefined();
  expect(cache.get('c')).toBe(5);
  cache.set('c', 1);
  cache.set('f', 1);
  cache.set('g', 1);
  expect(cache.get('e')).toBeUndefined();
  expect(cache.get('c')).toBe(1);
});
