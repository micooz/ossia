import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { collectAudioLicenses } from '../../../scripts/package/materials.mjs';

// Bundle plain text rather than dependency paths, symlinks or executable web content.
const cwd = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(cwd, '../../..');
const output = path.join(cwd, 'gen/apple/ossia-mobile_iOS/Notices.json');
const notices = new Map();
const audio = new Map();
function include(name, license, dir, declared, repository) {
  const files = fs
    .readdirSync(dir)
    .filter(
      (file) =>
        /^(licen[cs]e|copying|notice|copyright)/i.test(file) &&
        fs.statSync(path.join(dir, file)).isFile(),
    )
    .map((file) => path.join(dir, file));
  if (declared) files.push(path.resolve(dir, declared));
  notices.set(
    name,
    [
      license,
      files.length === 0 && repository,
      ...[...new Set(files)]
        .sort((a, b) => a.localeCompare(b))
        .map((file) => fs.readFileSync(file, 'utf8')),
    ]
      .filter(Boolean)
      .join('\n\n'),
  );
}
function cargo(...args) {
  return execFileSync('cargo', args, { cwd, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
}
const target = 'aarch64-apple-ios';
const { packages } = JSON.parse(
  cargo('metadata', '--locked', '--format-version', '1', '--filter-platform', target),
);
const runtime = new Set(
  cargo(
    'tree',
    '--locked',
    '--target',
    target,
    '-e',
    'normal,no-proc-macro',
    '--features',
    'custom-protocol',
    '--prefix',
    'none',
    '--format',
    '{p}',
  )
    .split('\n')
    .map((line) => line.split(' ').slice(0, 2).join(' ')),
);
for (const pkg of packages) {
  const name = pkg.name + ' v' + pkg.version;
  if (pkg.source && runtime.has(name))
    include(name, pkg.license, path.dirname(pkg.manifest_path), pkg.license_file, pkg.repository);
}
// XcodeGen needs the resource before the first archive. Subsequent iOS
// builds supply the module IDs from the actual production output.
async function frontendModules() {
  if (process.argv.includes('--modules')) return JSON.parse(fs.readFileSync(0, 'utf8'));
  const { build } = await import('vite');
  const results = await build({
    root: path.dirname(cwd),
    build: { write: false },
    logLevel: 'silent',
  });
  return [results].flat().flatMap((result) =>
    result.output.flatMap((output) =>
      output.type === 'chunk'
        ? Object.entries(output.modules)
            .filter(([, mod]) => mod.renderedLength > 0)
            .map(([id]) => id)
        : output.originalFileNames,
    ),
  );
}

function readNotice(file) {
  const bytes = fs.readFileSync(file);
  // The original AVL Drumkits notice is a PDF. Extract on the build Mac.
  const text =
    bytes.subarray(0, 5).toString() === '%PDF-'
      ? execFileSync(
          'xcrun',
          ['--sdk', 'macosx', 'swift', path.join(cwd, 'extract-notice.swift'), file],
          { encoding: 'utf8' },
        )
      : new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  if (!text.trim() || text.includes('\0')) throw new Error(`Unreadable license: ${file}`);
  return text.trim();
}

const visited = new Set();
for (const id of await frontendModules()) {
  // pnpm can nest multiple package roots under .pnpm. Use the innermost
  // package that actually supplied the file, including scoped packages.
  const file = id.split('?')[0];
  const marker = '/node_modules/';
  const index = file.lastIndexOf(marker);
  if (index < 0 || !path.isAbsolute(file)) continue;
  const base = file.slice(0, index + marker.length);
  const parts = file.slice(base.length).split('/');
  const dir = path.join(base, ...parts.slice(0, parts[0].startsWith('@') ? 2 : 1));
  if (visited.has(dir)) continue;
  visited.add(dir);
  const pkg = JSON.parse(fs.readFileSync(path.join(dir, 'package.json'), 'utf8'));
  if (!pkg.name.startsWith('@ossia/')) include(pkg.name + ' v' + pkg.version, pkg.license, dir);
}

const temp = fs.mkdtempSync(path.join(path.dirname(output), '.notices-'));
try {
  for (const bank of collectAudioLicenses(path.join(root, 'resources/audio'), temp)) {
    audio.set(
      bank.name,
      [
        bank.license,
        bank.author,
        bank.attribution,
        bank.source,
        bank.licenseUrl,
        bank.processing,
        ...(bank.sources ?? []).map((s) =>
          [
            s.name,
            s.author,
            s.source,
            s.license,
            s.licenseUrl,
            '',
            readNotice(path.join(temp, s.notice)),
          ].join('\n'),
        ),
      ]
        .filter(Boolean)
        .join('\n\n'),
    );
  }
} finally {
  fs.rmSync(temp, { recursive: true });
}
const software = {
  Ossia: fs.readFileSync(path.join(root, 'LICENSE'), 'utf8'),
  ...Object.fromEntries(notices),
};
fs.writeFileSync(output, JSON.stringify({ software, audio: Object.fromEntries(audio) }));
