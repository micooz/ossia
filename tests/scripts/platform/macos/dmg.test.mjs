import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import { run } from '../../../../scripts/package/common.mjs';
import { convertDmg, detachDmg } from '../../../../scripts/package/dmg.mjs';

test.skipIf(process.platform !== 'darwin')(
  'detach releases a writable image after its volume has already unmounted',
  { timeout: 60_000 },
  () => {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia dmg '));
    const image = path.join(root, 'test.dmg');
    const destination = path.join(root, 'compressed.dmg');
    let device;
    try {
      run('hdiutil', ['create', '-size', '12m', '-fs', 'HFS+', '-volname', 'OssiaTest', image]);
      const attached = run('hdiutil', [
        'attach',
        '-readwrite',
        '-nobrowse',
        '-noautoopen',
        '-mountrandom',
        '/Volumes',
        image,
      ]);
      device = attached.match(/^\/dev\/disk\d+\b/m)?.[0];
      assert.ok(device, attached);
      const mount = attached.match(/\/Volumes\/[^\n]+/)?.[0].trim();
      assert.ok(mount, attached);
      run('hdiutil', ['unmount', mount]);
      assert.ok(!fs.existsSync(mount));
      assert.ok(fs.existsSync(device));

      detachDmg(image);
      assert.ok(!fs.existsSync(device));
      device = undefined;
      detachDmg(image);
      convertDmg(image, destination);
      run('hdiutil', ['verify', destination]);
    } finally {
      if (device && fs.existsSync(device)) run('hdiutil', ['detach', device]);
      fs.rmSync(root, { recursive: true, force: true });
    }
  },
);
