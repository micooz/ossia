import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import COS from 'cos-nodejs-sdk-v5';
import { test, vi } from 'vite-plus/test';

import { soundPack, buildPacks, soundReleases } from '../../../scripts/audio/packs.mjs';
import { OSSIA_SOURCE } from '../../../scripts/release/download-source.mjs';
import { publishSounds } from '../../../scripts/release/sounds.mjs';

const { unzipSync } = createRequire(new URL('../../../packages/ui/package.json', import.meta.url))(
  'fflate',
);
const audio = new URL('../../../packages/ui/public/audio/', import.meta.url);

vi.mock('cos-nodejs-sdk-v5', () => ({ default: vi.fn() }));

// Each release check compresses and verifies the real sound libraries.
vi.setConfig({ testTimeout: 30_000 });

test('pre-publication stages only new sound packs and verifies existing objects on retry', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'ossia-sounds-'));
  const targets = [...new Map(soundReleases().map((r) => [r.id, r])).values()];
  const tag = targets.at(-1).tag;
  const objects = new Map();
  const uploadFile = vi.fn(({ Key, FilePath }) => objects.set(Key, readFileSync(FilePath)));
  COS.mockImplementation(function () {
    return {
      uploadFile,
      headObject({ Key }) {
        if (!objects.has(Key)) throw Object.assign(new Error('missing'), { statusCode: 404 });
      },
    };
  });
  try {
    buildPacks(dir);
    const sources = new Map();
    for (const entry of targets) {
      if (entry.tag === tag) continue;
      const bytes = readFileSync(join(dir, entry.file));
      objects.set(`dependencies/sounds/${entry.id}/${entry.revision}/${entry.file}`, bytes);
      sources.set(
        `https://github.com/micooz/ossia/releases/download/${entry.tag}/${entry.file}`,
        bytes,
      );
    }
    vi.stubGlobal('fetch', async (url, options) => {
      assert.equal(options.method, 'HEAD');
      const bytes = url.startsWith(OSSIA_SOURCE + '/')
        ? objects.get(url.slice(OSSIA_SOURCE.length + 1))
        : sources.get(url);
      assert.ok(bytes, url);
      return new Response(null, { headers: { 'Content-Length': String(bytes.length) } });
    });
    await publishSounds(tag, dir, {});
    assert.equal(uploadFile.mock.calls.length, targets.filter((r) => r.tag === tag).length);
    uploadFile.mockClear();
    await publishSounds(tag, dir, {});
    const entry = targets.at(-1);
    objects.set(
      `dependencies/sounds/${entry.id}/${entry.revision}/${entry.file}`,
      new Uint8Array(entry.size - 1),
    );
    await assert.rejects(publishSounds(tag, dir, {}), /Content-Length/);
    assert.equal(uploadFile.mock.calls.length, 0);
  } finally {
    vi.unstubAllGlobals();
    COS.mockReset();
    rmSync(dir, { recursive: true, force: true });
  }
});

test('pinned sound packs preserve the complete mappings, recordings and notices', ({
  onTestFinished,
}) => {
  const dir = mkdtempSync(join(tmpdir(), 'ossia-pinned-'));
  onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
  const catalog = JSON.parse(readFileSync(new URL('manifest.json', audio), 'utf8'));
  const targets = new Map(soundReleases().map((r) => [r.id, r]));
  assert.ok(!targets.has('piano'));
  assert.deepEqual(
    buildPacks(dir),
    [...targets.values()].map((r) => r.file),
  );
  for (const [id, entry] of targets) {
    const zip = readFileSync(join(dir, entry.file));
    const files = unzipSync(zip);
    const bank = catalog.instruments[id];
    assert.deepEqual(JSON.parse(Buffer.from(files['manifest.json']).toString()), {
      version: 1,
      instruments: { [id]: bank },
    });
    for (const name of [
      ...bank.samples.flatMap((s) => [s.ogg, s.mp3]),
      ...(bank.sources ?? []).map((s) => s.notice),
      ...(bank.notice ? [bank.notice] : []),
    ]) {
      assert.ok(readFileSync(new URL(name, audio)).equals(files[name]), name);
    }
  }
});
test('normal releases upload only newly introduced archives', () => {
  const targets = [...new Map(soundReleases().map((r) => [r.id, r])).values()];
  for (const tag of new Set(targets.map((r) => r.tag))) {
    assert.deepEqual(
      buildPacks(undefined, { tag, releaseOnly: true }),
      targets.filter((r) => r.tag === tag).map((r) => r.file),
    );
  }
  assert.deepEqual(buildPacks(undefined, { tag: 'v9.9.9', releaseOnly: true }), []);
});

test('later releases verify both pinned URLs and reject a truncated mirror', async () => {
  const targets = new Map(soundReleases().map((r) => [r.id, r]));
  const sources = new Map();
  for (const entry of targets.values()) {
    const { id, tag, file, revision } = entry;
    const { zip, metadata } = soundPack(id);
    assert.deepEqual({ ...metadata, tag }, entry);
    sources.set(`https://github.com/micooz/ossia/releases/download/${tag}/${file}`, zip);
    sources.set(`${OSSIA_SOURCE}/dependencies/sounds/${id}/${revision}/${file}`, zip);
  }
  const seen = new Set();
  vi.stubGlobal('fetch', async (url, options) => {
    assert.equal(options.method, 'HEAD');
    assert.ok(sources.has(url), url);
    seen.add(url);
    return new Response(null, { headers: { 'Content-Length': String(sources.get(url).length) } });
  });
  try {
    await publishSounds('v9.9.9', 'no-new-archives');
    assert.deepEqual(seen, new Set(sources.keys()));
    const mirror = [...sources.keys()].find((url) => url.startsWith(OSSIA_SOURCE));
    sources.set(mirror, new Uint8Array(sources.get(mirror).length - 1));
    await assert.rejects(publishSounds('v9.9.9'), /Content-Length/);
  } finally {
    vi.unstubAllGlobals();
  }
});
