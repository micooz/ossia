import { afterEach, expect, test, vi } from 'vite-plus/test';

import { createStaticSource } from '../src/source.ts';

const url = new URL('https://example.org/music/scores/study/manifest.json');
const manifest = {
  schemaVersion: 1,
  slug: 'study',
  title: { zh: '练习曲', en: 'Study' },
  revision: 'snapshot',
  render: { renderKey: 'engraving', manifest: { sourceHash: 'source', pages: [{ page: 1 }] } },
};
afterEach(() => vi.unstubAllGlobals());

test('resolve assets under the host prefix and cache by publication revision', async () => {
  const files = new Map([
    ['manifest.json', JSON.stringify(manifest)],
    [
      'geometry.json?v=snapshot',
      JSON.stringify({ renderKey: 'engraving', sourceHash: 'source', pages: [] }),
    ],
    ['pages/1.svg?v=snapshot', '<svg/>'],
  ]);
  const load = vi.fn(async (path: URL) => {
    const file = files.get(path.href.replace('https://example.org/music/scores/study/', ''));
    return file ? new Response(file) : new Response(null, { status: 404 });
  });
  vi.stubGlobal('fetch', load);
  const controller = new AbortController();
  const source = await createStaticSource(url)(controller.signal);
  expect(source.audioBase.href).toBe('https://example.org/music/audio/');
  expect(source.render.renderKey).toBe('snapshot');
  const geometry = await source.geometry(source.render.renderKey);
  expect(geometry.renderKey).toBe(source.render.renderKey);
  const page = await source.page(source.render.renderKey, 1, controller.signal);
  expect(await page.text()).toBe('<svg/>');
  await expect(source.playback('previous')).rejects.toThrow('revision changed');
  expect(load).toHaveBeenCalledTimes(3);
});

test.each([
  { renderKey: 'other', sourceHash: 'source' },
  { renderKey: 'engraving', sourceHash: 'other' },
])('reject stale resources %o', async (resource) => {
  vi.stubGlobal('fetch', async (path: URL) =>
    Response.json(path.href === url.href ? manifest : resource),
  );
  const source = await createStaticSource(url)(new AbortController().signal);
  await expect(source.geometry(source.render.renderKey)).rejects.toThrow('Inconsistent');
  await expect(source.playback(source.render.renderKey)).rejects.toThrow('Inconsistent');
});

test('reject unsupported formats before loading any score files', async () => {
  const load = vi.fn(async () => Response.json({ ...manifest, schemaVersion: 2 }));
  vi.stubGlobal('fetch', load);
  await expect(createStaticSource(url)(new AbortController().signal)).rejects.toThrow(
    'unsupported',
  );
  expect(load).toHaveBeenCalledTimes(1);
});

test('reject other snapshot keys before reading pages and forward cancellation', async () => {
  const load = vi.fn(async (path: URL, _init?: RequestInit) =>
    path.href === url.href ? Response.json(manifest) : new Response('<svg/>'),
  );
  vi.stubGlobal('fetch', load);
  const source = await createStaticSource(url)(new AbortController().signal);
  const { signal } = new AbortController();
  await expect(source.page('old', 1, signal)).rejects.toThrow('revision changed');
  expect(load).toHaveBeenCalledTimes(1);
  await source.page(source.render.renderKey, 1, signal);
  expect(load.mock.calls[1]?.[1]?.signal).toBe(signal);
});
