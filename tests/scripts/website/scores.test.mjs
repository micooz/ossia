import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { unzipSync, zipSync } from 'fflate';
import { afterEach, test, vi } from 'vite-plus/test';

import { auditPlayback } from '../../../scripts/verify/playback-audit.mjs';
import * as packages from '../../../scripts/website/package.mjs';
import { audioFiles, publishScore, readScores } from '../../../scripts/website/scores.mjs';
import { backend, options } from './score-fixture.mjs';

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
    { listed: 'false' },
    { order: 0.5 },
  ]) {
    writeFileSync(path, JSON.stringify({ ...score, ...invalid }));
    assert.throws(() => readScores(root), /Invalid score manifest/);
  }
  score.categories = ['piano', 'ensemble'];
  score.order = 10;
  score.listed = false;
  score.source = { zh: '曲集', en: 'Collection' };
  score.subtitle = { zh: '二重奏', en: 'Duet' };
  score.author = { zh: '原作者', en: 'Composer' };
  score.rights = {
    composition: 'public-domain',
    edition: 'Example edition (1885)',
    sourceUrl: 'https://example.org/edition',
    adaptation: { zh: '吉他改编版。', en: 'Edited for guitar.' },
    license: { credit: 'Editor', name: 'Example license', url: 'https://example.org/license' },
  };
  for (const invalid of [
    { edition: { en: 'Edition' } },
    { adaptation: 'Edited for guitar.' },
    { adaptation: { en: 'Edited for guitar.' } },
    { adaptation: { zh: '吉他改编版。', en: '  ' } },
    { composition: 'unknown' },
    { sourceUrl: 'javascript:void(0)' },
    { license: null },
    { license: { ...score.rights.license, url: 'file:///private' } },
    { license: { ...score.rights.license, credit: '' } },
  ]) {
    writeFileSync(path, JSON.stringify({ ...score, rights: { ...score.rights, ...invalid } }));
    assert.throws(() => readScores(root), /Invalid score manifest/);
  }
  writeFileSync(path, JSON.stringify({ ...score, author: { zh: '原作者' } }));
  assert.throws(() => readScores(root), /Invalid score manifest/);
  writeFileSync(path, JSON.stringify(score));
  await publishScore('update', { slug: options.slug, document: options.document }, root);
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
  const { instruments } = JSON.parse(files.get('audio/manifest.json'));
  assert.deepEqual(Object.keys(instruments), ['piano', 'violin']);
  const catalog = JSON.parse(readFileSync('resources/audio/manifest.json', 'utf8'));
  assert.deepEqual(instruments.piano, catalog.instruments.piano);
  for (const { gain, ogg, mp3 } of instruments.piano.samples) {
    assert.ok(files.get('audio/' + ogg)?.length);
    assert.ok(files.get('audio/' + mp3)?.length);
    assert.ok(Math.abs(20 * Math.log10(gain)) <= 2.001);
  }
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
}, 30_000);

test('each published playhead visits ordered, locatable columns across repeats', () => {
  for (const { slug } of readScores()) {
    const root = new URL(`../../../website/public/scores/${slug}/`, import.meta.url);
    const read = (file) => JSON.parse(readFileSync(new URL(file, root), 'utf8'));
    const playback = read('playback.json');
    assert.ok(playback.columns?.length, slug);
    let previous = -Infinity;
    for (const { startSeconds } of playback.columns) {
      assert.ok(
        startSeconds >= 0 && startSeconds < playback.durationSeconds && startSeconds > previous,
        `${slug} at ${startSeconds}`,
      );
      previous = startSeconds;
    }
    const report = auditPlayback(playback, read('geometry.json'));
    assert.equal(report.located, playback.columns.length, slug);
    assert.deepEqual(
      report.issues.filter((issue) => issue.kind === 'backward' || issue.kind === 'outside-page'),
      [],
      slug,
    );
  }
}, 30_000);

test('prepend new scores and keep updated scores in place', async ({ onTestFinished }) => {
  const temp = mkdtempSync(join(tmpdir(), 'ossia-newest-'));
  onTestFinished(() => rmSync(temp, { recursive: true, force: true }));
  const root = join(temp, 'public', 'scores');
  backend();
  for (const slug of ['a', 'z', 'b']) await publishScore('add', { ...options, slug }, root);
  await publishScore('update', { ...options, slug: 'a' }, root);
  assert.deepEqual(
    readScores(root).map((score) => score.slug),
    ['b', 'z', 'a'],
  );
});

test('sort by descending addition order, then slug, with unranked scores last', async ({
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
    ['b', 'd', 'c', 'a', 'e'],
  );
});

test('publish editable sources only by opt-in, preserving practice keys and verifying each update', async ({
  onTestFinished,
}) => {
  const temp = mkdtempSync(join(tmpdir(), 'ossia-source-'));
  onTestFinished(() => rmSync(temp, { recursive: true, force: true }));
  const root = join(temp, 'public', 'scores');
  const folder = join(temp, 'documents', options.document);
  const sourcePath = join(folder, 'score.ly');
  mkdirSync(folder, { recursive: true });
  const data = backend();
  const context = data['documents/' + options.document + '/context'];
  function render(source) {
    const sourceHash = createHash('sha256').update(source).digest('hex');
    context.document = { ...context.document, sourcePath, sourceHash };
    context.render.manifest.sourceHash = sourceHash;
    data['renders/one/geometry'].sourceHash = sourceHash;
    data['renders/one/playback'].sourceHash = sourceHash;
    writeFileSync(sourcePath, source);
    return sourceHash;
  }
  // Pages runs with just Node.js. Stand in for the publishing binary while exercising
  // the same validator that reads the committed Rust-generated packages above.
  const encoder = vi
    .spyOn(packages, 'encodePackage')
    .mockImplementation((source, title, instruments) => {
      const sourceHash = createHash('sha256').update(source).digest('hex');
      return Buffer.from(
        zipSync({
          'manifest.json': Buffer.from(
            JSON.stringify({ version: 2, title, sourceHash, instruments }),
          ),
          'score.ly': source,
        }),
      );
    });
  onTestFinished(() => encoder.mockRestore());
  const original = '{ s1 }';
  const sourceHash = render(original);
  await publishScore('add', options, root);
  const [initial] = readScores(root);
  assert.equal(initial.import, undefined);
  await publishScore('update', { ...options, import: 'on' }, root);
  const [published] = readScores(root);
  assert.equal(initial.revision, published.revision);
  const file = join(root, options.slug, 'score.ossia');
  const archive = readFileSync(file);
  assert.deepEqual(published.import, {
    package: 'score.ossia',
    sha256: createHash('sha256').update(archive).digest('hex'),
    bytes: archive.length,
  });
  assert.throws(() => readFileSync(join(root, options.slug, 'score.ly')), /ENOENT/);
  const contents = unzipSync(archive);
  assert.deepEqual(JSON.parse(Buffer.from(contents['manifest.json']).toString()), {
    version: 2,
    title: published.title,
    sourceHash,
    instruments: { 2: 'violin' },
  });
  assert.equal(Buffer.from(contents['score.ly']).toString(), original);
  writeFileSync(file, 'damaged');
  assert.throws(() => readScores(root), /Invalid score package/);
  writeFileSync(file, archive);
  const manifestPath = join(root, options.slug, 'manifest.json');
  for (const { extra, error } of [
    { extra: { 'annotations.json': Buffer.from('[]') }, error: /Unexpected or oversized/ },
    { extra: { 'score.ly': Buffer.from('{ s2 }') }, error: /Source or instrument mismatch/ },
  ]) {
    const altered = zipSync({ ...contents, ...extra });
    writeFileSync(file, altered);
    writeFileSync(
      manifestPath,
      JSON.stringify({
        ...published,
        import: {
          package: 'score.ossia',
          bytes: altered.length,
          sha256: createHash('sha256').update(altered).digest('hex'),
        },
      }),
    );
    assert.throws(() => readScores(root), error);
  }
  writeFileSync(file, archive);
  writeFileSync(manifestPath, JSON.stringify(published));
  writeFileSync(sourcePath, '{ s4 }');
  await assert.rejects(publishScore('update', options, root), /Source changed/);
  render('\\include "private.ly"');
  await assert.rejects(publishScore('update', options, root), /self-contained/);
  assert.deepEqual(readFileSync(file), archive);
  render('{ s2 }');
  await publishScore('update', options, root);
  assert.equal(Buffer.from(unzipSync(readFileSync(file))['score.ly']).toString(), '{ s2 }');
  await publishScore('update', { ...options, import: 'off' }, root);
  assert.equal(readScores(root)[0].import, undefined);
  assert.throws(() => readFileSync(file), /ENOENT/);
});
