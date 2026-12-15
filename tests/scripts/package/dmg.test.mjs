import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import { convertDmg, detachDmg } from '../../../scripts/package/dmg.mjs';

function conversionFiles({ onTestFinished }) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-convert-'));
  onTestFinished(() => fs.rmSync(root, { recursive: true, force: true }));
  return { writable: path.join(root, 'input.dmg'), destination: path.join(root, 'output.dmg') };
}

function conversionError(stderr) {
  return Object.assign(new Error('hdiutil convert failed'), { status: 1, stderr });
}

test('DMG conversion retries a locked image without reusing partial output', (context) => {
  const { writable, destination } = conversionFiles(context);
  fs.writeFileSync(writable, 'source');
  const delays = [];
  let attempts = 0;
  const convert = (command, args) => {
    assert.equal(command, 'hdiutil');
    assert.deepEqual(args.slice(0, 2), ['convert', writable]);
    assert.equal(args[args.indexOf('-o') + 1], destination);
    assert.equal(fs.readFileSync(writable, 'utf8'), 'source');
    attempts += 1;
    fs.writeFileSync(destination, attempts === 1 ? 'partial' : 'complete', { flag: 'wx' });
    if (attempts === 1) {
      throw conversionError('hdiutil: convert failed - Resource temporarily unavailable\n');
    }
  };
  convertDmg(writable, destination, convert, (seconds) => delays.push(seconds));
  assert.deepEqual(delays, [1]);
  assert.equal(fs.readFileSync(destination, 'utf8'), 'complete');
});

test('DMG conversion bounds retries for localized lock errors and throws the last error', (context) => {
  const { writable, destination } = conversionFiles(context);
  const delays = [];
  const errors = [];
  const convert = (_, args) => {
    assert.ok(args.includes('-verbose'));
    const error = conversionError('资源暂时不可用.hdiutil: convert: result: 35\n');
    errors.push(error);
    throw error;
  };
  assert.throws(
    () => convertDmg(writable, destination, convert, (seconds) => delays.push(seconds)),
    (error) => error === errors.at(-1),
  );
  assert.equal(errors.length, 5);
  assert.deepEqual(delays, [1, 2, 3, 4]);
});

test('DMG conversion reports permanent errors immediately', (context) => {
  const { writable, destination } = conversionFiles(context);
  const failure = conversionError(
    'hdiutil: convert: result: 2\nhdiutil: convert failed - 无此文件或目录\n',
  );
  const convert = () => {
    throw failure;
  };
  assert.throws(
    () => convertDmg(writable, destination, convert, () => assert.fail('unexpected retry')),
    (error) => error === failure,
  );
});

test('DMG detach accepts a missing volume only after the mount point disappears', () => {
  const mount = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-detach-'));
  const failure = Object.assign(new Error('detach failed'), {
    status: 1,
    stderr: 'hdiutil: detach failed - 无此文件或目录\n',
  });
  const detach = () => {
    throw failure;
  };
  try {
    assert.throws(
      () => detachDmg(mount, detach, () => {}),
      (error) => error === failure,
    );
  } finally {
    fs.rmdirSync(mount);
  }
  detachDmg(mount, detach, () => assert.fail('the volume is already gone'));
});

test('DMG detach retries transient failures and reports a persistent error', () => {
  let attempts = 0;
  const failure = new Error('resource busy');
  detachDmg(
    '/Volumes/test',
    () => {
      attempts += 1;
      if (attempts < 3) throw failure;
    },
    () => {},
  );
  assert.equal(attempts, 3);

  attempts = 0;
  assert.throws(
    () =>
      detachDmg(
        '/Volumes/test',
        () => {
          attempts += 1;
          throw failure;
        },
        () => {},
      ),
    (error) => error === failure,
  );
  assert.equal(attempts, 5);
});
