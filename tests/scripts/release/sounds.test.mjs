import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

import { test, vi } from 'vite-plus/test';

import { soundPack, buildPacks, soundReleases } from '../../../scripts/audio/packs.mjs';
import { OSSIA_SOURCE } from '../../../scripts/release/download-source.mjs';
import { publishSounds } from '../../../scripts/release/sounds.mjs';

const { unzipSync } = createRequire(new URL('../../../packages/ui/package.json', import.meta.url))(
  'fflate',
);
const audio = new URL('../../../packages/ui/public/audio/', import.meta.url);

test('pinned sound packs preserve the complete mappings, recordings and notices', () => {
  const catalog = JSON.parse(readFileSync(new URL('manifest.json', audio), 'utf8'));
  const targets = new Map(soundReleases().map((r) => [r.id, r]));
  assert.ok(!targets.has('piano'));
  assert.deepEqual(
    buildPacks(),
    [...targets.values()].map((r) => r.file),
  );
  for (const [id, entry] of targets) {
    const { zip, metadata } = soundPack(id);
    assert.deepEqual({ ...metadata, tag: entry.tag }, entry);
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

test('later releases verify both pinned URLs and reject a changed mirror', async () => {
  const targets = new Map(soundReleases().map((r) => [r.id, r]));
  const sources = new Map();
  for (const { id, tag, file, revision } of targets.values()) {
    const { zip } = soundPack(id);
    sources.set(`https://github.com/micooz/ossia/releases/download/${tag}/${file}`, zip);
    sources.set(`${OSSIA_SOURCE}/dependencies/sounds/${id}/${revision}/${file}`, zip);
  }
  const seen = new Set();
  vi.stubGlobal('fetch', async (url) => {
    assert.ok(sources.has(url), url);
    seen.add(url);
    return new Response(sources.get(url));
  });
  try {
    await publishSounds('v9.9.9', 'no-new-archives');
    assert.deepEqual(seen, new Set(sources.keys()));
    const mirror = [...sources.keys()].find((url) => url.startsWith(OSSIA_SOURCE));
    sources.set(mirror, new Uint8Array(sources.get(mirror).length));
    await assert.rejects(publishSounds('v9.9.9'), /Sound checksum mismatch/);
  } finally {
    vi.unstubAllGlobals();
  }
});
