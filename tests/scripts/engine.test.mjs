import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import {
  candidateRoots,
  hostTarget,
  install,
  parseLock,
  readLock,
  sha256,
  verifyTree,
  writeWindowsFontconfig,
  writeInventory,
} from '../../scripts/engine/engine.mjs';

test('Windows verification font configuration uses available fonts and an isolated cache', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-fontconfig-'));
  try {
    const windows = path.join(root, 'Windows & system');
    const local = path.join(root, 'local');
    fs.mkdirSync(path.join(windows, 'Fonts'), { recursive: true });
    fs.mkdirSync(path.join(local, 'Microsoft/Windows/Fonts'), { recursive: true });
    const config = writeWindowsFontconfig(root, { WINDIR: windows, LOCALAPPDATA: local });
    const xml = fs.readFileSync(config, 'utf8');
    assert.ok(xml.includes('Windows &amp; system/Fonts'));
    assert.ok(xml.includes('local/Microsoft/Windows/Fonts'));
    assert.ok(xml.includes('<cachedir prefix="xdg">fontconfig</cachedir>'));
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('engine lock declares actual launchers', () => {
  const lock = parseLock(
    fs.readFileSync(new URL('../../vendor/ENGINE.lock', import.meta.url), 'utf8'),
  );
  const docs = JSON.parse(
    fs.readFileSync(new URL('../../vendor/DOCS.lock', import.meta.url), 'utf8'),
  );
  assert.equal(lock.version, docs.version);
  for (const version of ['2.27', '../engine', null]) {
    assert.throws(() => parseLock(JSON.stringify({ ...lock, version })));
  }
  assert.equal(Object.keys(lock.targets).length, 4);
  for (const target of Object.values(lock.targets)) {
    assert.deepEqual(Object.keys(target.tools).sort(), ['lilypond', 'musicxml2ly']);
  }
  assert.equal(lock.targets['mingw-x86_64'].tools.musicxml2ly.program, 'bin/python.exe');
  assert.deepEqual(lock.targets['mingw-x86_64'].tools.musicxml2ly.args, ['bin/musicxml2ly.py']);
  assert.throws(() => parseLock('{"schemaVersion":2}'));
  assert.throws(() => hostTarget('linux', 's390x'));
  const { roots } = candidateRoots(undefined, { OSSIA_LILYPOND_ROOT: '/explicit/developer/root' });
  assert.deepEqual(roots, [{ src: 'env', dir: '/explicit/developer/root' }]);
});

test('resource inventory detects corruption, omitted files, and traversal', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-engine-inventory-'));
  try {
    const lock = {
      target: hostTarget(),
      engineBuildId: 'fixture',
      archive: { sha256: 'a'.repeat(64) },
      requiredDirectories: ['data'],
      tools: {},
    };
    fs.mkdirSync(path.join(root, 'data'));
    fs.writeFileSync(path.join(root, 'data/input'), 'original');
    writeInventory(root, lock);
    verifyTree(root, lock, false);
    fs.writeFileSync(path.join(root, 'data/input'), 'modified');
    assert.throws(() => verifyTree(root, lock, false), /damaged/);
    writeInventory(root, lock);
    fs.writeFileSync(path.join(root, 'additional'), 'unexpected');
    assert.throws(() => verifyTree(root, lock, false), /incomplete/);
    fs.rmSync(path.join(root, 'additional'));
    const inventory = JSON.parse(fs.readFileSync(path.join(root, 'resources.json'), 'utf8'));
    inventory.files[0].path = '../outside';
    fs.writeFileSync(path.join(root, 'resources.json'), JSON.stringify(inventory));
    assert.throws(() => verifyTree(root, lock, false));
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('missing or corrupted archive never destroys an existing engine', async () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-engine-prepare-'));
  try {
    fs.mkdirSync(path.join(root, 'vendor'));
    fs.copyFileSync(
      new URL('../../vendor/ENGINE.lock', import.meta.url),
      path.join(root, 'vendor/ENGINE.lock'),
    );
    const lock = readLock(root);
    const dir = path.join(root, 'vendor/lilypond', lock.tag);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'keep'), 'keep');
    await assert.rejects(install(root), /archive missing/);
    fs.mkdirSync(path.join(root, 'vendor/dist'), { recursive: true });
    fs.writeFileSync(path.join(root, 'vendor/dist', lock.archive.file), 'corrupted archive');
    await assert.rejects(install(root), /archive missing/);
    assert.equal(fs.readFileSync(path.join(dir, 'keep'), 'utf8'), 'keep');
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('preparation applies the locked patch before inventory and preserves the old engine on failure', async () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-engine-patch-'));
  try {
    const vendor = path.join(root, 'vendor');
    const dist = path.join(vendor, 'dist');
    const patches = path.join(vendor, 'patches');
    const source = path.join(root, 'upstream');
    for (const dir of [dist, patches, path.join(source, 'bin')])
      fs.mkdirSync(dir, { recursive: true });
    const converter = 'bin/musicxml2ly.py';
    fs.writeFileSync(path.join(source, converter), 'upstream\n');
    fs.writeFileSync(path.join(source, 'fixture.go'), 'test module');
    const patch = path.join(patches, 'fixture.patch');
    fs.writeFileSync(
      patch,
      '--- a/libexec/musicxml2ly\n+++ b/libexec/musicxml2ly\n@@ -1 +1 @@\n-upstream\n+patched\n',
    );
    const archive = path.join(dist, 'fixture.tar.gz');
    execFileSync('tar', ['-czf', archive, '-C', root, 'upstream']);
    const lock = {
      schemaVersion: 1,
      version: '9.8.7',
      patches: [{ file: 'patches/fixture.patch', sha256: sha256(patch) }],
      targets: {
        'mingw-x86_64': {
          engineBuildId: 'fixture',
          archive: {
            file: path.basename(archive),
            sha256: sha256(archive),
            stripPrefix: 'upstream/',
          },
          requiredDirectories: ['bin'],
          tools: { musicxml2ly: { program: converter, args: [converter] } },
        },
      },
    };
    fs.writeFileSync(path.join(vendor, 'ENGINE.lock'), JSON.stringify(lock));
    const opts = { target: 'mingw-x86_64', skipNative: true };
    const { dir, lock: targetLock } = await install(root, opts);
    assert.equal(fs.readFileSync(path.join(dir, converter), 'utf8'), 'patched\n');
    assert.equal(sha256(path.join(dir, 'licenses/ossia-patches/fixture.patch')), sha256(patch));
    verifyTree(dir, targetLock, false);
    fs.writeFileSync(patch, 'unexpected change');
    await assert.rejects(install(root, opts), /patch checksum mismatch/);
    verifyTree(dir, targetLock, false);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
