import assert from 'node:assert/strict';
import { cpSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { createServer } from 'vite-plus';
import { test, vi } from 'vite-plus/test';

import { scorePages } from '../../../website/scores/pages.mjs';

test('the running dev server tracks score additions and removals', async ({ onTestFinished }) => {
  const temp = mkdtempSync(join(tmpdir(), 'ossia-dev-'));
  const publicDir = join(temp, 'public');
  const root = join(publicDir, 'scores');
  mkdirSync(root, { recursive: true });
  const staged = join(temp, 'staged');
  const published = join(root, 'goldberg-aria');
  cpSync('website/public/scores/goldberg-aria', staged, { recursive: true });
  const server = await createServer({
    root: 'website',
    configFile: false,
    publicDir,
    appType: 'mpa',
    plugins: [scorePages()],
    server: { host: '127.0.0.1', port: 0, watch: { usePolling: true, interval: 50 } },
    optimizeDeps: { noDiscovery: true },
  });
  onTestFinished(async () => {
    await server.close();
    rmSync(temp, { recursive: true, force: true });
  });
  await server.listen();
  const get = (path) => fetch(new URL(path, server.resolvedUrls.local[0]));
  async function check(visible) {
    const catalog = await (await get('/scores/')).text();
    assert.equal(catalog.includes('href="./goldberg-aria/"'), visible);
    const detail = await get('/scores/goldberg-aria/');
    assert.equal(detail.status, visible ? 200 : 404);
    if (visible) assert.match(await detail.text(), /"slug":"goldberg-aria"/);
    const audio = await (await get('/audio/manifest.json')).json();
    assert.equal('piano' in audio.instruments, visible);
  }
  await check(false);
  renameSync(staged, published);
  await vi.waitFor(() => check(true), { timeout: 3000 });
  renameSync(published, staged);
  await vi.waitFor(() => check(false), { timeout: 3000 });
});
