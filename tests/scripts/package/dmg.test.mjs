import assert from 'node:assert/strict';

import { test } from 'vite-plus/test';

import { detachDmg } from '../../../scripts/package/dmg.mjs';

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
