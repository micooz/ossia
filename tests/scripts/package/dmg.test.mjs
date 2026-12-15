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

function diskFixture(context, devices) {
  const { writable } = conversionFiles(context);
  fs.writeFileSync(writable, 'source');
  const detached = [];
  const image = (file, device) => ({
    'image-path': file,
    'system-entities': [{ 'dev-entry': device + 's1' }, { 'dev-entry': device }],
  });
  return {
    writable,
    detached,
    execute: (command, args, options) => {
      if (command === 'plutil') return options.input;
      assert.equal(command, 'hdiutil');
      if (args[0] === 'info') {
        const images = [image('/another.dmg', '/dev/disk1')];
        const device = devices.shift();
        if (device) images.push(image(fs.realpathSync(writable), device));
        return JSON.stringify({ images });
      }
      assert.equal(args[0], 'detach');
      detached.push(args[1]);
    },
  };
}

test('detach targets the whole disk even when the volume has no mount point', (context) => {
  const { writable, detached, execute } = diskFixture(context, ['/dev/disk2']);
  detachDmg(writable, execute);
  detachDmg(writable, execute);
  assert.deepEqual(detached, ['/dev/disk2']);
});

test('detach checks the image again before retrying a busy device', (context) => {
  const { writable, detached, execute } = diskFixture(context, ['/dev/disk2', '/dev/disk3']);
  detachDmg(
    writable,
    (...args) => {
      const result = execute(...args);
      if (detached.length === 1 && args[1][0] === 'detach') throw new Error('busy');
      return result;
    },
    () => {},
  );
  assert.deepEqual(detached, ['/dev/disk2', '/dev/disk3']);
});

test('a successful command cannot mask a disk that remains attached', (context) => {
  const { writable, detached, execute } = diskFixture(context, Array(6).fill('/dev/disk2'));
  assert.throws(() => detachDmg(writable, execute), /Image still attached/);
  assert.equal(detached.length, 5);
});

test('detach reports the last error for a persistently busy image', (context) => {
  const { writable, detached, execute } = diskFixture(context, Array(6).fill('/dev/disk2'));
  const failure = new Error('resource busy');
  const busy = (...args) => {
    const result = execute(...args);
    if (args[1][0] === 'detach') throw failure;
    return result;
  };
  assert.throws(
    () => detachDmg(writable, busy, () => {}),
    (error) => error === failure,
  );
  assert.equal(detached.length, 5);
});
