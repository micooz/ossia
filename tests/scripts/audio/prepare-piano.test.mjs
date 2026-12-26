import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';

import { test } from 'vite-plus/test';

const audio = new URL('../../../packages/ui/public/audio/', import.meta.url);
const { piano } = JSON.parse(readFileSync(new URL('manifest.json', audio), 'utf8')).instruments;

test('the piano preserves the original center samples and supplies two independent strikes per root', () => {
  assert.deepEqual(piano.pianoVelocities, [48, 80, 112]);
  const roots = Map.groupBy(piano.samples, (sample) => sample.pitch);
  const recordings = new Set();
  for (let key = 21; key <= 108; key += 3) {
    const layers = roots.get(key).toSorted((a, b) => a.minVelocity - b.minVelocity);
    assert.deepEqual(
      layers.map((s) => [s.minVelocity, s.maxVelocity]),
      [
        [1, 63],
        [64, 95],
        [96, 127],
      ],
    );
    const center = layers[1];
    const note = ['C', 'Ds', 'Fs', 'A'][(key % 12) / 3] + (Math.floor(key / 12) - 1);
    assert.equal(center.name, note);
    assert.equal(new Set(layers.map((layer) => layer.sourceFile)).size, 3);
    for (const codec of ['ogg', 'mp3']) {
      assert.equal(center[codec], `salamander/${note}.${codec}`);
      for (const layer of layers) {
        const bytes = readFileSync(new URL(layer[codec], audio));
        assert.ok(bytes.length > 0);
        const hash = createHash('sha256').update(bytes).digest('hex');
        assert.ok(!recordings.has(hash), layer[codec]);
        recordings.add(hash);
      }
    }
    for (const layer of layers.slice(0, -1)) {
      assert.ok(layer.correlationToNext >= 0 && layer.correlationToNext <= 1);
    }
    assert.equal(layers.at(-1).correlationToNext, undefined);
  }
  assert.equal(roots.size, 30);
});
