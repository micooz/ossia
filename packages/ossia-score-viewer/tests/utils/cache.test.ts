import { expect, test } from 'vite-plus/test';

import { cachedRequest, LruCache } from '../../src/utils/cache.ts';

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

test('consuming a prefetched value preserves upcoming entries when the budget shrinks', () => {
  const cache = new LruCache<string, number>(3, 4, (bytes) => bytes);
  cache.setByteLimit(8);
  cache.set('playing', 4);
  cache.set('next', 4);
  expect(cache.peek('playing')).toBe(4);
  cache.setByteLimit(4);
  expect(cache.has('playing')).toBe(false);
  expect(cache.get('next')).toBe(4);
});

test('concurrent loads share one request and failures allow a retry', async () => {
  const requests = new Map<string, Promise<number>>();
  const first = cachedRequest(requests, 'timeline', () => Promise.reject(new Error('offline')));
  expect(cachedRequest(requests, 'timeline', async () => 42)).toBe(first);
  await expect(first).rejects.toThrow('offline');
  expect(requests.size).toBe(0);
  await expect(cachedRequest(requests, 'timeline', async () => 42)).resolves.toBe(42);
  expect(requests.size).toBe(0);
});

test('an older completion cannot remove a replacement request', async () => {
  const requests = new Map<string, Promise<number>>();
  const first = cachedRequest(requests, 'score', async () => 1);
  const replacement = Promise.resolve(2);
  requests.set('score', replacement);
  await first;
  expect(requests.get('score')).toBe(replacement);
});
