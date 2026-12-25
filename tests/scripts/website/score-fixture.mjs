import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';

import { vi } from 'vite-plus/test';

const id = '10e46088-29f0-4dd7-a3c2-a285c0225229';
const document = { documentId: id, sourceHash: 'source', headVersionId: 'head', dirty: false };
export const options = { document: id, slug: 'duo', zh: '二重奏', en: 'Duo', version: 'head' };
const raw = '<svg viewBox="0 0 1 1"><a href="textedit://private.ly"><path d="M0 0"/></a></svg>';

export function backend() {
  const pages = [1, 2].map((page) => ({
    page,
    sha256: createHash('sha256').update(raw).digest('hex'),
    bytes: Buffer.byteLength(raw),
  }));
  const render = {
    renderKey: 'one',
    manifest: {
      sourceHash: document.sourceHash,
      pages,
      optionsHash: 'options',
      diagnostics: [{ message: '/Users/name/private.ly' }],
    },
  };
  const metadata = { renderKey: render.renderKey, sourceHash: document.sourceHash };
  const parts = [
    { id: '1', instrument: 'piano' },
    { id: '2', instrument: 'flute' },
  ];
  const data = {
    ['documents/' + id + '/context']: { document, render },
    ['documents/' + id + '/settings']: { instruments: { 2: 'violin' } },
    'renders/one/geometry': {
      ...metadata,
      pages: pages.map(({ page }) => ({
        page,
        elements: [{ region: { label: 'source excerpt', elementKind: 'NoteHead' } }],
      })),
    },
    'renders/one/playback': {
      ...metadata,
      parts,
      notes: parts.map(({ id: partId, instrument }) => ({ partId, instrument })),
      durationSeconds: 1,
    },
    'renders/one/pages/1': raw,
    'renders/one/pages/2': raw,
  };
  vi.stubGlobal('fetch', async (url, init) => {
    const request = new Request(url, init);
    assert.equal(request.method, 'GET');
    assert.equal(request.url.startsWith('http://127.0.0.1:3212/api/v1/'), true);
    const response = data[request.url.split('/api/v1/')[1]];
    assert.ok(response);
    return typeof response === 'string' ? new Response(response) : Response.json(response);
  });
  return data;
}
