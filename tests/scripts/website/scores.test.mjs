import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, test, vi } from 'vite-plus/test';

import { audioFiles, publishScore, readScores } from '../../../scripts/website/scores.mjs';

const id = '10e46088-29f0-4dd7-a3c2-a285c0225229';
const document = { documentId: id, sourceHash: 'source', headVersionId: 'head', dirty: false };
const options = { document: id, slug: 'duo', zh: '二重奏', en: 'Duo', version: 'head' };
const raw = '<svg viewBox="0 0 1 1"><a href="textedit://private.ly"><path d="M0 0"/></a></svg>';

function backend() {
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

afterEach(() => vi.unstubAllGlobals());

test('publish two pages with compatible sound overrides, portable metadata and stable updates', async ({
  onTestFinished,
}) => {
  const temp = mkdtempSync(join(tmpdir(), 'ossia-publish-'));
  onTestFinished(() => rmSync(temp, { recursive: true, force: true }));
  const root = join(temp, 'public', 'scores');
  const data = backend();
  await publishScore('add', options, root);
  const [score] = readScores(root);
  assert.deepEqual(score.instruments, ['piano', 'violin']);
  assert.deepEqual(
    score.render.manifest.pages.map(({ path }) => path),
    ['pages/1.svg', 'pages/2.svg'],
  );
  assert.doesNotMatch(JSON.stringify(score), /private\.ly|documentId/);
  assert.doesNotMatch(readFileSync(join(root, 'duo', 'geometry.json'), 'utf8'), /source excerpt/);
  const path = join(root, 'duo', 'manifest.json');
  for (const invalid of [
    { category: 'game' },
    { categories: 'piano' },
    { categories: ['ensemble', 'unknown'] },
    { categories: ['piano', 'piano'] },
    { source: { en: 'Collection' } },
    { order: -1 },
    { order: 0.5 },
  ]) {
    writeFileSync(path, JSON.stringify({ ...score, ...invalid }));
    assert.throws(() => readScores(root), /Invalid score manifest/);
  }
  score.categories = ['piano', 'ensemble'];
  score.order = 10;
  score.source = { zh: '曲集', en: 'Collection' };
  score.subtitle = { zh: '二重奏', en: 'Duet' };
  score.author = { zh: '原作者', en: 'Composer' };
  writeFileSync(path, JSON.stringify({ ...score, author: { zh: '原作者' } }));
  assert.throws(() => readScores(root), /Invalid score manifest/);
  writeFileSync(path, JSON.stringify(score));
  await publishScore('update', { slug: options.slug, document: id }, root);
  assert.deepEqual(readScores(root), [score]);
  await assert.rejects(publishScore('add', options, root), /already exists/);
  await assert.rejects(
    publishScore('update', { ...options, version: 'old' }, root),
    /selected version/,
  );
  data['renders/one/pages/1'] = 'changed';
  await assert.rejects(publishScore('update', options, root), /Stale or damaged/);
  data['renders/one/playback'].renderKey = 'two';
  await assert.rejects(publishScore('update', options, root), /one render/);
  assert.deepEqual(readScores(root), [score]);
  writeFileSync(join(root, 'duo', 'private.ly'), '');
  assert.throws(() => readScores(root), /Unexpected public score files/);
});

test('reject unsafe score names before reading the document', async () => {
  for (const slug of ['../duo', './duo', 'A', 'x y', 'scores/duo', ''])
    await assert.rejects(publishScore('add', { ...options, slug }), /Invalid score slug/);
});

test('build a deduplicated subset of audio files and preserve notices', () => {
  const files = audioFiles([{ instruments: ['piano', 'violin'] }, { instruments: ['piano'] }]);
  assert.deepEqual(Object.keys(JSON.parse(files.get('audio/manifest.json')).instruments), [
    'piano',
    'violin',
  ]);
  assert.ok(files.has('audio/salamander/README'));
  assert.ok(files.has('audio/violin/LICENSE.txt'));
  assert.ok(!files.has('audio/guitar/E2.mp3'));
  assert.throws(() => audioFiles([{ instruments: ['unknown'] }]), /Missing sample bank/);
});

test('the public examples are complete and playable', () => {
  const scores = readScores();
  assert.ok(scores.length);
  for (const score of scores) {
    assert.ok(score.instruments.length);
    assert.ok(score.render.manifest.pages.length);
  }
});

test('order scores by rank, then by slug, with unranked scores last', async ({
  onTestFinished,
}) => {
  const temp = mkdtempSync(join(tmpdir(), 'ossia-order-'));
  onTestFinished(() => rmSync(temp, { recursive: true, force: true }));
  const root = join(temp, 'public', 'scores');
  backend();
  for (const [slug, order] of Object.entries({ a: undefined, b: 10, c: 0, d: 10, e: undefined })) {
    await publishScore('add', { ...options, slug }, root);
    const file = join(root, slug, 'manifest.json');
    const manifest = JSON.parse(readFileSync(file, 'utf8'));
    writeFileSync(file, JSON.stringify({ ...manifest, order }));
  }
  assert.deepEqual(
    readScores(root).map((score) => score.slug),
    ['c', 'b', 'd', 'a', 'e'],
  );
});
