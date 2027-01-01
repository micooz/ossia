import { afterEach, expect, test, vi } from 'vite-plus/test';

import { makeApi } from '../../../src/score/utils/api.ts';
import { streamDiagnostics, reportBrowserFailure } from '../../../src/score/utils/diagnostics.ts';

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test('a disconnected stream reports one recovery and omits raw errors and invalid identifiers', () => {
  const events: unknown[] = [];
  vi.stubGlobal('location', { search: '?documentId=private-name' });
  vi.stubGlobal('fetch', async (_url: string, options: RequestInit) => {
    if (typeof options.body !== 'string') throw new Error('expected a JSON report');
    events.push(JSON.parse(options.body));
  });
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  const controller = new AbortController();
  const observe = streamDiagnostics(controller.signal);
  observe('connected');
  observe('event-read', 'private', new Error('secret'));
  observe('event-read');
  const id = 'aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa';
  observe('connected', id);
  observe('connected', id);
  controller.abort();
  observe('event-parse');
  reportBrowserFailure('audio-decode', new Error('secret'), { format: 'ogg', requestId: id });
  expect(events).toEqual([
    { failure: 'event-read', documentId: null, requestId: null },
    { failure: 'event-recovered', documentId: null, requestId: id, durationMs: expect.any(Number) },
    { failure: 'audio-decode', documentId: null, requestId: id, format: 'ogg' },
  ]);
});

test('distinguishes resync, broken data and oversized frames from normal cancellation', async () => {
  const api = makeApi(() => 'en-US');
  const snapshot = { instanceId: 'server', seq: 0 };
  for (const [frame, expected] of [
    ['event: resync-required\ndata: {}\n\n', 'event-resync'],
    ['event: runtime\ndata: {\n\n', 'event-parse'],
    ['x'.repeat(1024 * 1024 + 1), 'event-oversize'],
  ] as const) {
    vi.stubGlobal(
      'fetch',
      async () => new Response(frame, { headers: { 'X-Ossia-Request-Id': 'req' } }),
    );
    const observe = vi.fn();
    const result = api.events(snapshot, () => {}, observe);
    if (expected === 'event-resync') await result;
    else await expect(result).rejects.toThrow();
    expect(observe.mock.calls).toEqual([
      ['connected', 'req'],
      [expected, 'req'],
    ]);
  }
});
