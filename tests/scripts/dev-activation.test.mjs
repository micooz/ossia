import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { test } from 'vite-plus/test';

import {
  activationUrl,
  desktopEndpoint,
  windowsHandlerCommand,
} from '../../packages/desktop/scripts/dev-activation.mjs';
import { scoreScheme } from '../../website/scores/import.ts';
import { verifyDevelopmentRelay } from './helpers/dev-activation.mjs';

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

test('Windows and Mac dev sites use an isolated scheme and release sites keep ossia', () => {
  for (const platform of ['Win32', 'Win64', 'MacIntel']) {
    assert.equal(scoreScheme(true, platform), 'ossia-dev');
    assert.equal(scoreScheme(false, platform), 'ossia');
  }
  assert.equal(scoreScheme(true, 'Linux x86_64'), 'ossia');
});

test('Windows relay quotes the Node executable, checkout and URL without a command shell', () => {
  const [exe, , options] = windowsHandlerCommand();
  assert.equal(exe, 'powershell.exe');
  assert.equal(options.env.OSSIA_DEV_CLASSES, 'Software\\Classes');
  assert.equal(
    options.env.OSSIA_DEV_OPEN_COMMAND,
    `"${process.execPath}" "${fileURLToPath(new URL('../../packages/desktop/scripts/dev-activation.mjs', import.meta.url))}" --url "%1"`,
  );
});

test('Windows relay rejects other homes, remote pipes and malformed endpoints', () => {
  const home = 'C:\\文档\\Ossia Dev\\.ossia';
  const endpoint = '\\\\.\\pipe\\ossia-' + '1'.repeat(64);
  const runtime = { home: home.toLowerCase() };
  assert.equal(desktopEndpoint(home, { runtime, endpoint }, 'win32'), endpoint + '.desktop');
  for (const bad of ['C:\\Users\\test\\.ossia', '.ossia', home + '-other']) {
    assert.throws(() => desktopEndpoint(home, { runtime: { home: bad }, endpoint }, 'win32'));
  }
  for (const bad of [
    endpoint + '.desktop',
    endpoint.slice(1),
    endpoint.replace('.', 'host'),
    'other',
  ]) {
    assert.throws(() => desktopEndpoint(home, { runtime, endpoint: bad }, 'win32'));
  }
});

test.skipIf(process.platform === 'win32')(
  'development links reach the checkout desktop socket',
  verifyDevelopmentRelay,
);
