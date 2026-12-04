import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import {
  candidateRoots,
  hostTarget,
  install,
  lilytubBuilds,
  linkedCrates,
  parseLock,
  readLock,
  verifyTree,
  writeInventory,
} from '../../scripts/engine/engine.mjs';

test('engine lock declares actual launchers', () => {
  const lock = parseLock(
    fs.readFileSync(new URL('../../vendor/ENGINE.lock', import.meta.url), 'utf8'),
  );
  assert.equal(Object.keys(lock.targets).length, 4);
  assert.equal(lock.targets['mingw-x86_64'].tools.musicxml2ly.program, 'bin/python.exe');
  assert.deepEqual(lock.targets['mingw-x86_64'].tools.musicxml2ly.args, ['bin/musicxml2ly.py']);
  assert.equal(lock.targets['mingw-x86_64'].tools.lilypond.program, 'lilytub/bin/lilytub.exe');
  assert.equal(lock.targets['darwin-arm64'].tools.lilypond.program, 'lilytub/bin/lilytub');
  assert.throws(() => parseLock('{"schemaVersion":2}'));
  assert.throws(() => hostTarget('linux', 's390x'));
  const { roots } = candidateRoots(undefined, { OSSIA_LILYPOND_ROOT: '/explicit/developer/root' });
  assert.deepEqual(roots, [{ src: 'env', dir: '/explicit/developer/root' }]);
});

test('LilyTub comes from the workspace crate, and build ids name its locked version', () => {
  const lock = parseLock(
    fs.readFileSync(new URL('../../vendor/ENGINE.lock', import.meta.url), 'utf8'),
  );
  assert.equal(lock.lilytub, undefined);
  const manifest = fs.readFileSync(
    new URL('../../packages/ossia-lilytub/Cargo.toml', import.meta.url),
    'utf8',
  );
  const version = manifest.match(/^lilytub = "=(\S+)"$/m)[1];
  for (const entry of Object.values(lock.targets))
    assert.ok(entry.engineBuildId.startsWith(`lilytub-${version}-`), entry.engineBuildId);
});

test('a cross build writes the LilyTub data with a host build', () => {
  assert.deepEqual(lilytubBuilds('darwin-arm64', 'darwin-arm64'), ['darwin-arm64']);
  assert.deepEqual(lilytubBuilds('mingw-x86_64', 'darwin-arm64'), ['mingw-x86_64', 'darwin-arm64']);
});

test('LilyTub licenses cover the registry crates linked into the binary', () => {
  const pkg = (name, version, source) => [`${name}@${version}`, { name, version, source }];
  const registry = 'registry+https://github.com/rust-lang/crates.io-index';
  const packages = new Map([
    pkg('ossia-lilytub', '0.1.0', null),
    pkg('lilytub', '0.1.11', registry),
    pkg('regex', '1.12.2', registry),
    pkg('cc', '1.2.0', registry),
  ]);
  const tree = [
    'ossia-lilytub v0.1.0 (/work/ossia/packages/ossia-lilytub)',
    'lilytub v0.1.11',
    'regex v1.12.2',
    'regex v1.12.2 (*)',
    '',
  ].join('\r\n');
  assert.deepEqual(
    linkedCrates(tree, packages).map((p) => `${p.name}@${p.version}`),
    ['lilytub@0.1.11', 'regex@1.12.2'],
  );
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
