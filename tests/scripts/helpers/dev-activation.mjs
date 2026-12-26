import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { once } from 'node:events';
import { copyFileSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';

/** Exercise the actual relay executable against a disposable desktop listener. */
export async function verifyDevelopmentRelay() {
  const windows = process.platform === 'win32';
  const root = realpathSync.native(mkdtempSync(path.join(tmpdir(), 'Ossia 开发-')));
  const home = path.join(root, '.ossia');
  const script = path.join(root, 'packages/desktop/scripts/dev-activation.mjs');
  const endpoint = windows
    ? '\\\\.\\pipe\\ossia-' + randomBytes(32).toString('hex')
    : path.join('/tmp', 'ossia-' + randomBytes(12).toString('hex'));
  let frame = Buffer.alloc(0);
  const server = createServer((client) => {
    client.on('data', (chunk) => {
      frame = Buffer.concat([frame, chunk]);
      if (frame.length >= 9 && frame.length >= 9 + frame.readUInt32BE(5)) client.end('ok');
    });
  });
  try {
    mkdirSync(path.dirname(script), { recursive: true });
    copyFileSync(
      new URL('../../../packages/desktop/scripts/dev-activation.mjs', import.meta.url),
      script,
    );
    mkdirSync(path.join(home, 'run'), { recursive: true });
    writeFileSync(
      path.join(home, 'run/runtime.json'),
      JSON.stringify({ runtime: { home }, endpoint }),
    );
    server.listen(endpoint + '.desktop');
    await once(server, 'listening');
    const link = 'ossia-dev://import/practice?v=1&session=abc&revision=123';
    const invoke = (...args) =>
      promisify(execFile)(process.execPath, [script, ...args], {
        windowsHide: true,
        timeout: 5000,
      });
    if (windows) {
      await assert.rejects(invoke('--url', path.join(home, 'file.ossia')));
      await assert.rejects(invoke('--url', link, 'extra'));
      await invoke('--url', link);
    } else await invoke(link);
    assert.equal(frame.subarray(0, 5).toString(), 'open\n');
    assert.equal(frame.readUInt32BE(5), frame.length - 9);
    assert.equal(frame.subarray(9).toString(), link.replace('ossia-dev:', 'ossia:'));
  } finally {
    server.close();
    rmSync(root, { recursive: true, force: true });
  }
}
