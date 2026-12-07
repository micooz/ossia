import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import {
  collectNpmLicenses,
  collectRustLicenses,
  fetchMusic21Bsd,
  rustDependencies,
} from '../../../scripts/package/materials.mjs';

function temporaryRoot() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-package-test-'));
}

test(
  'Rust notice inventory follows the desktop executable dependency tree',
  { timeout: 60_000 },
  () => {
    const host = execFileSync('rustc', ['-vV'], { encoding: 'utf8' })
      .split('\n')
      .find((line) => line.startsWith('host: '))
      .slice('host: '.length);
    const names = new Set(rustDependencies(host).map((pkg) => pkg.name));
    assert.ok(names.has('ossia-desktop'));
    assert.ok(names.has('tauri'));
    assert.ok(names.has('imagequant'));
    assert.ok(names.has('ossia-models'));
    assert.ok(names.has('music21'));
    assert.ok(!names.has('ossia-api'));
  },
);

test('Rust materials include copyright notices alongside an explicit license file', () => {
  const root = temporaryRoot();
  try {
    const source = path.join(root, 'crate');
    const destination = path.join(root, 'licenses');
    fs.mkdirSync(source);
    fs.writeFileSync(path.join(source, 'LICENSE'), 'license');
    fs.writeFileSync(path.join(source, 'COPYRIGHT'), 'copyright');
    const [entry] = collectRustLicenses(
      [
        {
          name: 'example',
          version: '1.0.0',
          manifest_path: path.join(source, 'Cargo.toml'),
          license_file: 'LICENSE',
          license: 'MIT',
          source: 'registry',
        },
      ],
      destination,
    );
    assert.deepEqual(entry.licenseFiles, ['example@1.0.0/COPYRIGHT', 'example@1.0.0/LICENSE']);
    assert.equal(
      fs.readFileSync(path.join(destination, 'example@1.0.0/COPYRIGHT'), 'utf8'),
      'copyright',
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('Hayro embedded font and CMap licenses are included', () => {
  const root = temporaryRoot();
  try {
    const packages = ['hayro-font', 'hayro-cmap'].map((name) => {
      const source = path.join(root, name);
      fs.mkdirSync(path.join(source, 'assets'), { recursive: true });
      fs.writeFileSync(path.join(source, 'LICENSE-MIT'), 'crate license');
      fs.writeFileSync(
        path.join(source, 'assets', name === 'hayro-font' ? 'LICENSE_FOXIT' : 'LICENSE.txt'),
        'asset license',
      );
      return {
        name,
        version: '1',
        manifest_path: path.join(source, 'Cargo.toml'),
        license: 'MIT',
        source: 'registry',
      };
    });
    const destination = path.join(root, 'licenses');
    const entries = collectRustLicenses(packages, destination);
    assert.ok(entries[0].licenseFiles.includes('hayro-font@1/LICENSE_FOXIT'));
    assert.ok(entries[1].licenseFiles.includes('hayro-cmap@1/LICENSE.txt'));
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('music21 materials include its AGPL and upstream BSD licenses', () => {
  const root = temporaryRoot();
  try {
    const source = path.join(root, 'crate');
    const destination = path.join(root, 'licenses');
    fs.mkdirSync(source);
    fs.writeFileSync(path.join(source, 'LICENSE'), 'AGPL');
    fs.writeFileSync(path.join(source, 'README.md'), 'upstream attribution');
    const bsdPath = path.join(root, 'music21-BSD-3-Clause.txt');
    fs.writeFileSync(bsdPath, 'Copyright Michael Scott Asato Cuthbert');
    const [entry] = collectRustLicenses(
      [
        {
          name: 'music21',
          version: '0.22.0',
          manifest_path: path.join(source, 'Cargo.toml'),
          license_file: null,
          license: 'AGPL-3.0-only',
          source: 'registry',
        },
      ],
      destination,
      { music21BsdPath: bsdPath },
    );
    assert.ok(entry.licenseFiles.includes('music21@0.22.0/LICENSE'));
    assert.ok(entry.licenseFiles.includes('music21@0.22.0/README.md'));
    assert.ok(entry.licenseFiles.includes('music21@0.22.0/music21-BSD-3-Clause.txt'));
    assert.match(
      fs.readFileSync(path.join(destination, 'music21@0.22.0/music21-BSD-3-Clause.txt'), 'utf8'),
      /Michael Scott Asato Cuthbert/,
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('music21 BSD download requires a successful response and matching checksum', async () => {
  const root = temporaryRoot();
  try {
    const bytes = Buffer.from('upstream license');
    const expectedHash = createHash('sha256').update(bytes).digest('hex');
    const path = await fetchMusic21Bsd(root, {
      fetcher: async () => new Response(bytes),
      expectedHash,
    });
    assert.deepEqual(fs.readFileSync(path), bytes);
    await assert.rejects(
      fetchMusic21Bsd(root, { fetcher: async () => new Response(bytes), expectedHash: 'wrong' }),
      /checksum mismatch/,
    );
    await assert.rejects(
      fetchMusic21Bsd(root, { fetcher: async () => new Response('', { status: 404 }) }),
      /HTTP 404/,
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('Rust materials include a copyright file when it is the only local notice', () => {
  const root = temporaryRoot();
  try {
    const source = path.join(root, 'crate');
    const destination = path.join(root, 'licenses');
    fs.mkdirSync(source);
    fs.writeFileSync(path.join(source, 'COPYRIGHT'), 'license and attribution');
    const [entry] = collectRustLicenses(
      [
        {
          name: 'example',
          version: '1.0.0',
          manifest_path: path.join(source, 'Cargo.toml'),
          license_file: null,
          license: 'GPL-3.0-or-later',
          source: 'registry',
        },
      ],
      destination,
    );
    assert.deepEqual(entry.licenseFiles, ['example@1.0.0/COPYRIGHT']);
    assert.equal(entry.missingLicenseText, true);
    assert.equal(
      fs.readFileSync(path.join(destination, 'example@1.0.0/COPYRIGHT'), 'utf8'),
      'license and attribution',
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('npm license inventory does not expose local dependency paths', () => {
  const root = temporaryRoot();
  try {
    const source = path.join(root, 'dependency');
    const destination = path.join(root, 'licenses');
    fs.mkdirSync(source);
    fs.writeFileSync(path.join(source, 'LICENSE'), 'license');
    const groups = {
      MIT: [{ name: '@tauri-apps/api', versions: ['1.0.0'], paths: [source] }],
    };
    const entries = collectNpmLicenses(destination, groups);
    assert.equal(entries.length, 1);
    assert.deepEqual(entries[0].licenseFiles, ['LICENSE']);
    assert.ok(!JSON.stringify(entries).includes(root));
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
