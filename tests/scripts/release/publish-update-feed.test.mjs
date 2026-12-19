import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';

import { test } from 'vite-plus/test';

import { publishUpdateFeed } from '../../../scripts/release/publish-update-feed.mjs';

const installers = [
  'ossia-darwin-arm64.zip',
  'ossia-darwin-arm64.dmg',
  'ossia-darwin-amd64.zip',
  'ossia-darwin-amd64.dmg',
  'ossia-windows-amd64.exe',
];

const sums = [...installers, 'ossia-sound-example.zip']
  .map((name) => createHash('sha256').update(name).digest('hex') + '  ' + name + '\n')
  .join('');

async function fixture() {
  const root = await mkdtemp(path.join(os.tmpdir(), 'ossia-publish-feed-'));
  const assets = path.join(root, 'release');
  const notes = path.join(root, 'notes.md');
  await mkdir(assets);
  for (const file of installers) await writeFile(path.join(assets, file), file);
  await writeFile(path.join(assets, 'ossia-0.1.0-beta.20-source.tar.gz'), 'source');
  await writeFile(path.join(assets, 'SHA256SUMS'), sums);
  await writeFile(notes, 'Release notes');
  return { root, assets, notes };
}

test('publishes the original checksums alongside every target and both macOS DMGs', async () => {
  const f = await fixture();
  const calls = [];
  try {
    await publishUpdateFeed({
      tag: 'v0.1.0-beta.20',
      assetDir: f.assets,
      notesFile: f.notes,
      upload: async (args) => calls.push(args),
    });
    assert.deepEqual(
      calls.map((args) => args[args.indexOf('--target') + 1]),
      ['darwin-arm64', 'darwin-amd64', 'windows-amd64'],
    );
    assert.deepEqual(
      calls.map((args) =>
        args.flatMap((arg, index) => (arg === '--extra' ? [path.basename(args[index + 1])] : [])),
      ),
      [
        ['ossia-darwin-arm64.dmg', 'SHA256SUMS'],
        ['ossia-darwin-amd64.dmg', 'SHA256SUMS'],
        ['SHA256SUMS'],
      ],
    );
    for (const args of calls) {
      assert.ok(args.includes('v0.1.0-beta.20'));
      assert.ok(args.includes(f.notes));
      assert.ok(!args.some((arg) => arg.endsWith('.tar.gz')));
    }
  } finally {
    await rm(f.root, { recursive: true, force: true });
  }
});

test('validates all inputs before uploading anything', async () => {
  const f = await fixture();
  let calls = 0;
  try {
    await rm(path.join(f.assets, 'ossia-windows-amd64.exe'));
    await assert.rejects(
      publishUpdateFeed({
        tag: 'v0.1.0-beta.20',
        assetDir: f.assets,
        notesFile: f.notes,
        upload: async () => calls++,
      }),
      /ossia-windows-amd64.exe/,
    );
    assert.equal(calls, 0);
  } finally {
    await rm(f.root, { recursive: true, force: true });
  }
});

test.each(['missing', 'incomplete', 'stale', 'duplicate'])(
  'rejects %s checksums before publishing any target',
  async (kind) => {
    const f = await fixture();
    try {
      const file = path.join(f.assets, 'SHA256SUMS');
      if (kind === 'missing') await rm(file);
      if (kind === 'incomplete')
        await writeFile(
          file,
          sums.replace('ossia-windows-amd64.exe', 'ossia-windows-amd64.exe.bak'),
        );
      if (kind === 'stale')
        await writeFile(path.join(f.assets, 'ossia-darwin-amd64.dmg'), 'changed');
      if (kind === 'duplicate') await writeFile(file, sums + sums);
      await assert.rejects(
        publishUpdateFeed({
          tag: 'v0.3.13',
          assetDir: f.assets,
          notesFile: f.notes,
          upload: async () => assert.fail('unexpected upload'),
        }),
        /SHA256SUMS/,
      );
    } finally {
      await rm(f.root, { recursive: true, force: true });
    }
  },
);

test('stops after an upload fails', async () => {
  const f = await fixture();
  let calls = 0;
  try {
    await assert.rejects(
      publishUpdateFeed({
        tag: 'v0.1.0-beta.20',
        assetDir: f.assets,
        notesFile: f.notes,
        upload: async () => {
          if (++calls === 2) throw new Error('upload failed');
        },
      }),
      /upload failed/,
    );
    assert.equal(calls, 2);
  } finally {
    await rm(f.root, { recursive: true, force: true });
  }
});

test('dry-run builds every feed using the real uploader without publishing', async () => {
  const f = await fixture();
  const requests = [];
  const server = http.createServer((request, response) => {
    const target = request.url.split('/')[1];
    requests.push(target);
    response.writeHead(200, { 'content-type': 'application/json' });
    response.end(JSON.stringify({ schemaVersion: 1, target, releases: [] }));
  });
  try {
    await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
    const stage = path.join(f.root, 'stage');
    await promisify(execFile)(
      process.execPath,
      [
        'scripts/release/mirrors.mjs',
        'publish-updates',
        '--tag',
        'v0.1.0-beta.20',
        '--asset-dir',
        f.assets,
        '--notes-file',
        f.notes,
        '--stage-dir',
        stage,
        '--dry-run',
      ],
      {
        cwd: process.cwd(),
        env: {
          ...process.env,
          OSSIA_RELEASES_URL: `http://127.0.0.1:${server.address().port}`,
          OSSIA_RELEASES_PREFIX: '',
          OSSIA_RELEASES_SECRET_ID: '',
          OSSIA_RELEASES_SECRET_KEY: '',
          OSSIA_RELEASES_SECURITY_TOKEN: '',
        },
      },
    );
    assert.equal(requests.length, 3);
    for (const target of requests) {
      const index = JSON.parse(await readFile(path.join(stage, target, 'index.json'), 'utf8'));
      assert.equal(index.releases[0].version, '0.1.0-beta.20');
      assert.equal(index.releases[0].body, 'Release notes');
      assert.equal(index.releases[0].assets.length, 1);
      const checksums = await readFile(path.join(stage, target, '0.1.0-beta.20', 'SHA256SUMS'));
      assert.deepEqual(checksums, Buffer.from(sums));
      assert.match(index.releases[0].assets[0].digest, /^sha256:[a-f0-9]{64}$/);
    }
  } finally {
    await new Promise((resolve) => server.close(resolve));
    await rm(f.root, { recursive: true, force: true });
  }
});
