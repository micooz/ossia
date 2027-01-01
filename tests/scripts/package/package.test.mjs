import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import {
  assertBuildable,
  assertClean,
  bundleOutputDirectories,
  clearBundleOutputs,
  specFor,
} from '../../../scripts/package/common.mjs';
import { packageOverlay, packageTarget } from '../../../scripts/package/package.mjs';
import { windowsInstallerArgs } from '../../../scripts/package/windows-install-state.mjs';

function temporaryRoot() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-package-test-'));
}

test('private resources stay untracked and out of the source archive', () => {
  const root = temporaryRoot();
  try {
    const privateFiles = ['.docs/private.md'];
    const publicFiles = [
      'packages/ossia-models/src/lib.rs',
      'website/index.html',
      'packages/ossia-backend/src/lib.rs',
      'scripts/release/cos.mjs',
      'scripts/release/download-source.mjs',
      'scripts/release/update-feed.mjs',
      'scripts/release/upload-update.mjs',
      'scripts/release/publish-update-feed.mjs',
      'scripts/release/mirrors.mjs',
      'scripts/release/mirror-verification.mjs',
    ];
    for (const file of [...privateFiles, ...publicFiles]) {
      fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      fs.writeFileSync(path.join(root, file), file);
    }
    fs.copyFileSync('.gitattributes', path.join(root, '.gitattributes'));
    fs.copyFileSync('.gitignore', path.join(root, '.gitignore'));
    execFileSync('git', ['init', '-q', root]);
    execFileSync('git', ['-C', root, 'add', '.']);
    const tracked = execFileSync('git', ['-C', root, 'ls-files'], { encoding: 'utf8' });
    for (const file of privateFiles) assert.ok(!tracked.split('\n').includes(file), file);
    execFileSync('git', [
      '-C',
      root,
      '-c',
      'user.name=Test',
      '-c',
      'user.email=test@example.invalid',
      'commit',
      '-qm',
      'test',
    ]);
    const archive = execFileSync('git', ['-C', root, 'archive', '--format=tar', 'HEAD']);
    const entries = execFileSync('tar', ['-tf', '-'], { input: archive, encoding: 'utf8' });
    for (const file of publicFiles) assert.ok(entries.includes(file), file);
    for (const file of privateFiles) assert.ok(!entries.includes(file), file);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('source packaging rejects modified tracked files and untracked files', () => {
  const root = temporaryRoot();
  try {
    execFileSync('git', ['init', '-q', root]);
    fs.writeFileSync(path.join(root, 'tracked'), 'committed');
    execFileSync('git', ['-C', root, 'add', 'tracked']);
    execFileSync('git', [
      '-C',
      root,
      '-c',
      'user.name=Test',
      '-c',
      'user.email=test@example.invalid',
      'commit',
      '-qm',
      'test',
    ]);
    assert.doesNotThrow(() => assertClean(root));
    fs.writeFileSync(path.join(root, 'tracked'), 'changed');
    assert.throws(() => assertClean(root), /clean/);
    execFileSync('git', ['-C', root, 'restore', 'tracked']);
    fs.writeFileSync(path.join(root, 'untracked'), 'new');
    assert.throws(() => assertClean(root), /clean/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('packaging cannot bypass source consistency checks', async () => {
  await assert.rejects(packageTarget('darwin-arm64', { allowDirty: true }), /dirty/i);
});

test('the package overlay disables the second UI build and keeps browser resources', () => {
  const stage = temporaryRoot();
  try {
    const { file } = packageOverlay(stage, 'darwin-arm64', { version: '9.8.7' });
    const config = JSON.parse(fs.readFileSync(file, 'utf8'));
    assert.equal(config.build?.beforeBuildCommand, null);
    assert.equal(
      config.bundle.resources[path.resolve('vendor/docs/lilypond/9.8.7') + path.sep],
      'docs/lilypond/9.8.7',
    );
    assert.equal(
      config.bundle.resources[path.resolve('packages/desktop/dist-browser') + path.sep],
      'ui',
    );
  } finally {
    fs.rmSync(stage, { recursive: true, force: true });
  }
});

test('Windows packages include the engine replacement hook', () => {
  const stage = temporaryRoot();
  try {
    const { file } = packageOverlay(stage, 'mingw-x86_64', { version: '9.8.7' });
    const {
      resources,
      windows: { nsis },
    } = JSON.parse(fs.readFileSync(file, 'utf8')).bundle;
    assert.equal(resources[path.join(stage, 'crt/msvcp140.dll')], 'msvcp140.dll');
    assert.equal(resources[path.join(stage, 'engine') + path.sep], 'engine');
    assert.equal(nsis.installerHooks, path.resolve('scripts/package/windows-installer.nsh'));
    assert.ok(fs.statSync(nsis.installerHooks).isFile());
  } finally {
    fs.rmSync(stage, { recursive: true, force: true });
  }
});

test('macOS packages follow the minimum for each native engine', () => {
  const base = JSON.parse(fs.readFileSync('packages/desktop/src-tauri/tauri.conf.json', 'utf8'));
  const stage = temporaryRoot();
  try {
    for (const [target, minimum] of [
      ['darwin-x86_64', '12.0'],
      ['darwin-arm64', '15.0'],
    ]) {
      const { file } = packageOverlay(stage, target, { version: '9.8.7' });
      const overlay = JSON.parse(fs.readFileSync(file, 'utf8'));
      const mac = { ...base.bundle.macOS, ...overlay.bundle.macOS };
      assert.equal(mac.minimumSystemVersion, minimum);
    }
  } finally {
    fs.rmSync(stage, { recursive: true, force: true });
  }
});

test('targets map to Rust triples and platform bundles', () => {
  assert.deepEqual(specFor('darwin-arm64'), {
    triple: 'aarch64-apple-darwin',
    bundles: ['app'],
    platform: 'macos',
    artifact: 'macos-arm64',
  });
  assert.equal(specFor('mingw-x86_64').triple, 'x86_64-pc-windows-msvc');
});

test('clearing bundle outputs removes stale installers', () => {
  const root = temporaryRoot();
  try {
    assert.deepEqual(bundleOutputDirectories(root, 'darwin-arm64'), [
      path.join(root, 'target/aarch64-apple-darwin/release/bundle/macos'),
    ]);

    const [nsis] = bundleOutputDirectories(root, 'mingw-x86_64');
    const sibling = path.join(path.dirname(nsis), 'msi');
    fs.mkdirSync(nsis, { recursive: true });
    fs.mkdirSync(sibling, { recursive: true });
    fs.writeFileSync(path.join(nsis, 'Ossia_0.1.0-beta.18_x64-setup.exe'), '');
    fs.writeFileSync(path.join(sibling, 'keep.txt'), '');

    clearBundleOutputs(root, 'mingw-x86_64');

    assert.equal(fs.existsSync(nsis), false);
    assert.equal(fs.existsSync(path.join(sibling, 'keep.txt')), true);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('packaging requires a locked engine archive', () => {
  const lock = { targets: { 'darwin-arm64': { archive: { sha256: 'a'.repeat(64) } } } };
  assert.equal(assertBuildable('darwin-arm64', lock).archive.sha256.length, 64);
  assert.throws(() => assertBuildable('mingw-x86_64', lock), /not locked/);
  assert.throws(
    () => assertBuildable('darwin-arm64', { archive: null }),
    /no built engine archive/,
  );
});

test('windows smoke installs do not create user shortcuts', () => {
  assert.deepEqual(windowsInstallerArgs('C:\\Temp\\Ossia'), ['/S', '/NS', '/D=C:\\Temp\\Ossia']);
});
