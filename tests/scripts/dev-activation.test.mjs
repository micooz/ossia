import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { test } from 'vite-plus/test';

import { activationUrl } from '../../packages/desktop/scripts/dev-activation.mjs';

test('development imports preserve the handshake and reject production URLs', () => {
  const suffix = '//import/example?v=1&session=abc&revision=123';
  assert.equal(activationUrl('ossia-dev:' + suffix), 'ossia:' + suffix);
  for (const value of [
    'ossia:' + suffix,
    'ossia-dev://other/x',
    'file:///tmp/x.ossia',
    'https://example.org/x.ossia',
    'relative.ossia',
    path.resolve('score.ly'),
  ]) {
    assert.throws(() => activationUrl(value));
  }
});

test('explicit local packages preserve spaces, Unicode and URL delimiters', () => {
  const file = path.resolve('测试 #1%.OSSIA');
  assert.equal(activationUrl(file), pathToFileURL(file).href);
});

test('only the packaged app declares production associations', () => {
  const config = (name) =>
    JSON.parse(
      readFileSync(new URL('../../packages/desktop/src-tauri/' + name, import.meta.url), 'utf8'),
    );
  const dev = config('tauri.dev.conf.json');
  const release = config('tauri.conf.json');
  assert.deepEqual(dev.bundle.fileAssociations, []);
  assert.deepEqual(dev.plugins['deep-link'].desktop.schemes, ['ossia-dev']);
  assert.ok(release.bundle.fileAssociations.some(({ ext }) => ext.includes('ossia')));
  assert.deepEqual(release.plugins['deep-link'].desktop.schemes, ['ossia']);
});
