import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import { detachDmg } from '../../../scripts/package/dmg.mjs';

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
