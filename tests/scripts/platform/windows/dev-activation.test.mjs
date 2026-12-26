import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';

import { test } from 'vite-plus/test';

import { windowsHandlerCommand } from '../../../../packages/desktop/scripts/dev-activation.mjs';
import { verifyDevelopmentRelay } from '../../helpers/dev-activation.mjs';

test.skipIf(process.platform !== 'win32')(
  'development links reach the checkout desktop named pipe',
  verifyDevelopmentRelay,
);

// Exercise the real Windows registry API under a disposable, non-Classes key.
test(
  'Windows development registration is exclusive, recoverable and scoped to ossia-dev',
  { skip: process.platform !== 'win32', timeout: 60000 },
  async () => {
    const base = 'Software\\OssiaDevTest-' + randomUUID();
    const registry = (action, key, ...args) => {
      const result = spawnSync('reg.exe', [action, 'HKCU\\' + base + key, ...args], {
        windowsHide: true,
        encoding: 'utf8',
      });
      if (result.error) throw result.error;
      return result;
    };
    const set = (key, value) =>
      assert.equal(registry('add', key, '/ve', '/d', value, '/f').status, 0);
    const get = (key) => registry('query', key, '/ve').stdout;
    const scheme = '\\ossia-dev';
    const open = scheme + '\\shell\\open\\command';
    const protectedKeys = ['\\ossia', '\\.ossia', '\\Ossia.Score'];
    const children = new Set();
    function launch(label) {
      const [exe, args, options] = windowsHandlerCommand();
      options.env.OSSIA_DEV_CLASSES = base;
      options.env.OSSIA_DEV_OPEN_COMMAND = `"C:\\${label} dev\\node.exe" "C:\\${label} dev\\relay.mjs" --url "%1"`;
      const child = spawn(exe, args, options);
      children.add(child);
      const closed = once(child, 'close').then(([code]) => {
        children.delete(child);
        return code;
      });
      let errors = '';
      child.stderr.on('data', (chunk) => {
        errors += chunk;
      });
      const ready = async () => {
        const message = await Promise.race([
          once(child.stdout, 'data').then(([data]) => data.toString()),
          closed.then(() => errors),
        ]);
        assert.match(message, /registered ossia-dev/);
      };
      return { child, closed, ready };
    }
    try {
      for (const key of protectedKeys) set(key, 'release');
      const first = launch('first');
      await first.ready();
      assert.match(get(open), /first dev/);
      assert.equal(registry('query', scheme, '/v', 'URL Protocol').status, 0);
      for (const key of protectedKeys) assert.match(get(key), /release/);
      const other = launch('other');
      assert.notEqual(await other.closed, 0);
      assert.match(get(open), /first dev/);
      first.child.kill();
      await first.closed;
      const replacement = launch('replacement');
      await replacement.ready();
      assert.match(get(open), /replacement dev/);
      replacement.child.stdin.end();
      assert.equal(await replacement.closed, 0);
      assert.equal(registry('query', scheme).status, 1);

      set(open, 'external');
      assert.notEqual(await launch('blocked').closed, 0);
      assert.match(get(open), /external/);
      assert.equal(registry('delete', scheme, '/f').status, 0);
      const final = launch('final');
      await final.ready();
      set(open, 'new-owner');
      final.child.stdin.end();
      assert.equal(await final.closed, 0);
      assert.match(get(open), /new-owner/);
      for (const key of protectedKeys) assert.match(get(key), /release/);
    } finally {
      await Promise.all(
        [...children].map(async (child) => {
          const closed = once(child, 'close');
          child.kill();
          await closed;
        }),
      );
      registry('delete', '', '/f');
    }
  },
);
