import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { readLock, verifyTree, refreshGoMtimes, sha256 } from '../engine/engine.mjs';
import { resolveBuildStamp, withReleaseVersion } from '../release/version.mjs';
import {
  APP_BUNDLE,
  APP_VERSION,
  BUILD_STAMP,
  ROOT,
  assertBuildable,
  assertClean,
  clearBundleOutputs,
  hostTarget,
  run,
  setBuildVersion,
  specFor,
  targetArg,
} from './common.mjs';
import { createDmg } from './dmg.mjs';
import { materials } from './materials.mjs';
import { verifyArtifacts } from './verify.mjs';
import { stageWindowsRuntime, windowsRuntimeFiles } from './windows-runtime.mjs';

function buildUI() {
  run('pnpm', ['--filter', '@ossia/desktop', 'build:ui'], { stdio: 'inherit' });
  run('pnpm', ['--filter', '@ossia/desktop', 'exec', 'vite', 'build', '--mode', 'browser'], {
    stdio: 'inherit',
  });
}

/** Write Tauri's packaging overrides for the selected target. */
export function packageOverlay(stage, target, entry) {
  const spec = specFor(target);
  const engine =
    spec.platform === 'windows'
      ? path.join(stage, 'engine')
      : path.join(ROOT, 'vendor/lilypond', `${entry.version}-${target}`);
  const docs = `docs/lilypond/${entry.version}`;
  const ui = path.join(ROOT, 'packages/desktop/dist-browser');
  const licenses = path.join(stage, 'materials/licenses');
  const config = {
    // buildUI already generated the types and prepared dist-tauri.
    build: { beforeBuildCommand: null },
    bundle: {
      resources: {
        [`${engine}${path.sep}`]: 'engine',
        [`${ui}${path.sep}`]: 'ui',
        [`${path.join(ROOT, 'vendor', docs)}${path.sep}`]: docs,
        [`${licenses}${path.sep}`]: 'licenses',
      },
    },
  };
  // The bundled Apple Silicon engraver requires macOS 15. Intel keeps the
  // minimum from the shared Tauri configuration.
  if (target === 'darwin-arm64') {
    config.bundle.macOS = { minimumSystemVersion: '15.0' };
  }
  if (spec.platform === 'windows') {
    for (const dll of windowsRuntimeFiles) {
      config.bundle.resources[path.join(stage, 'crt', dll)] = dll;
    }
    config.bundle.windows = {
      nsis: {
        compression: 'lzma',
        installerHooks: path.join(ROOT, 'scripts/package/windows-installer.nsh'),
      },
    };
  }
  const file = path.join(stage, 'tauri.package.conf.json');
  fs.writeFileSync(file, `${JSON.stringify(config, null, 2)}\n`);
  return { file, spec };
}

function findApp(target) {
  const triple = specFor(target).triple;
  const candidates = [
    path.join(ROOT, 'target', triple, 'release/bundle/macos', APP_BUNDLE),
    path.join(ROOT, 'target/release/bundle/macos', APP_BUNDLE),
  ];
  const app = candidates.find((candidate) => fs.existsSync(candidate));
  if (!app) throw new Error(`built app not found for ${target}`);
  return app;
}

async function normalizeEngine(app, target, entry) {
  const engine = path.join(app, 'Contents/Resources/engine');
  const inventory = JSON.parse(fs.readFileSync(path.join(engine, 'resources.json'), 'utf8'));
  if (inventory.engineBuildId !== entry.engineBuildId || inventory.target !== target) {
    throw new Error('bundled engine inventory does not match the lock');
  }
  for (const file of inventory.files) {
    const absolute = path.join(engine, file.path);
    const stat = fs.statSync(absolute);
    if (stat.size !== file.bytes || sha256(absolute) !== file.sha256) {
      throw new Error(`bundled engine resource is damaged: ${file.path}`);
    }
    if (file.executable && process.platform !== 'win32' && (stat.mode & 0o111) === 0) {
      fs.chmodSync(absolute, stat.mode | 0o755);
    }
  }
  await refreshGoMtimes(engine);
  verifyTree(engine, readLock(ROOT, target), target === hostTarget());
}

function checksums(files, destination) {
  const root = path.dirname(destination);
  const lines = files
    .filter((file) => fs.statSync(file).isFile())
    .sort()
    .map((file) => `${sha256(file)}  ${path.relative(root, file)}`);
  fs.writeFileSync(destination, `${lines.join('\n')}\n`);
}

function builtBinary(target) {
  const spec = specFor(target);
  const candidates = [
    path.join(ROOT, 'target', spec.triple, 'release', 'ossia'),
    path.join(ROOT, 'target', spec.triple, 'release', 'ossia.exe'),
    path.join(ROOT, 'target', spec.triple, 'release', 'ossia-desktop'),
    path.join(ROOT, 'target', spec.triple, 'release', 'ossia-desktop.exe'),
    path.join(ROOT, 'target/release/ossia'),
    path.join(ROOT, 'target/release/ossia.exe'),
    path.join(ROOT, 'target/release/ossia-desktop'),
    path.join(ROOT, 'target/release/ossia-desktop.exe'),
  ];
  const binary = candidates.find((candidate) => fs.existsSync(candidate));
  if (!binary) throw new Error(`built executable not found for ${target}`);
  return binary;
}

function assertBinaryVersion(target) {
  const output = run(builtBinary(target), ['--version']).trim();
  if (!output.includes(APP_VERSION)) {
    throw new Error(`built executable reports ${JSON.stringify(output)}, expected ${APP_VERSION}`);
  }
}

function peMachine(binary) {
  const image = fs.readFileSync(binary);
  if (image.length < 0x40 || image.toString('ascii', 0, 2) !== 'MZ') {
    throw new Error(`not a PE image: ${binary}`);
  }
  const offset = image.readUInt32LE(0x3c);
  if (offset + 6 > image.length || image.toString('ascii', offset, offset + 4) !== 'PE\0\0') {
    throw new Error(`invalid PE header: ${binary}`);
  }
  return image
    .readUInt16LE(offset + 4)
    .toString(16)
    .padStart(4, '0');
}

function verifyReleaseArtifacts(target, artifactDir, files) {
  const spec = specFor(target);
  const arm64 = spec.triple.startsWith('aarch64');
  if (spec.platform === 'windows') {
    const installers = files.filter((file) => file.endsWith('.exe'));
    if (installers.length !== 1)
      throw new Error(`expected one Windows installer, got ${installers.length}`);
    if (peMachine(builtBinary(target)) !== (arm64 ? 'aa64' : '8664')) {
      throw new Error(`unexpected Windows executable architecture for ${target}`);
    }
    assertBinaryVersion(target);
    return;
  }
  if (!fs.readdirSync(artifactDir).some((name) => name.endsWith('.dmg'))) {
    throw new Error(`expected a DMG for ${target}`);
  }
}

export async function packageTarget(target, options = {}) {
  if (options.allowDirty) throw new Error('packaging cannot use a dirty source tree');
  assertClean();
  if (!options.releaseTag) return buildPackage(target);

  const originalVersion = APP_VERSION;
  const originalStamp = BUILD_STAMP;
  try {
    return await withReleaseVersion(ROOT, options.releaseTag, async (version) => {
      setBuildVersion(version, resolveBuildStamp(version, options.releaseTag));
      return buildPackage(target);
    });
  } finally {
    setBuildVersion(originalVersion, originalStamp);
  }
}

async function buildPackage(target) {
  const lock = readLock(ROOT, target);
  const entry = assertBuildable(target, lock);
  const spec = specFor(target);
  const engine = path.join(ROOT, 'vendor/lilypond', `${entry.version}-${target}`);
  verifyTree(engine, lock, target === hostTarget() && process.platform !== 'win32');
  buildUI();
  const stage = path.join(ROOT, 'target/package', target);
  fs.rmSync(stage, { recursive: true, force: true });
  fs.mkdirSync(stage, { recursive: true });
  const material = materials(stage, target, entry);
  if (spec.platform === 'windows') await stageWindowsRuntime(stage, engine, entry);
  const config = packageOverlay(stage, target, entry);
  const tauri = path.join(
    ROOT,
    'packages/desktop/node_modules/.bin',
    process.platform === 'win32' ? 'tauri.cmd' : 'tauri',
  );
  clearBundleOutputs(ROOT, target);
  run(
    tauri,
    [
      'build',
      '--target',
      spec.triple,
      '--bundles',
      spec.bundles.join(','),
      '--no-sign',
      '--config',
      config.file,
    ],
    { cwd: path.join(ROOT, 'packages/desktop'), stdio: 'inherit' },
  );

  const artifactDir = path.join(ROOT, 'artifacts', spec.artifact);
  fs.rmSync(artifactDir, { recursive: true, force: true });
  fs.mkdirSync(artifactDir, { recursive: true });
  const files = [];
  if (spec.platform === 'macos') {
    console.log('Checking bundled engine resources');
    const app = findApp(target);
    await normalizeEngine(app, target, entry);
    const installed = path.join(artifactDir, APP_BUNDLE);
    run('ditto', [app, installed]);
    const zip = path.join(artifactDir, `ossia_${APP_VERSION}_${spec.triple}.app.zip`);
    console.log('Creating ZIP');
    run('ditto', ['-c', '-k', '--sequesterRsrc', '--keepParent', installed, zip]);
    files.push(zip);
    const disk = path.join(artifactDir, `ossia_${APP_VERSION}_${spec.triple}.dmg`);
    console.log('Creating DMG');
    createDmg(artifactDir, installed, disk);
    files.push(disk);
  } else {
    const bundleRoot = path.join(ROOT, 'target', spec.triple, 'release/bundle');
    for (const bundle of fs.existsSync(bundleRoot) ? fs.readdirSync(bundleRoot) : []) {
      const directory = path.join(bundleRoot, bundle);
      if (!fs.statSync(directory).isDirectory()) continue;
      for (const name of fs.readdirSync(directory)) {
        const source = path.join(directory, name);
        if (fs.statSync(source).isFile()) {
          const destination = path.join(artifactDir, name);
          fs.copyFileSync(source, destination);
          files.push(destination);
        }
      }
    }
  }
  fs.cpSync(material.destination, path.join(artifactDir, 'materials'), { recursive: true });
  verifyReleaseArtifacts(target, artifactDir, files);
  await verifyArtifacts(target, artifactDir, files, entry);
  checksums(files, path.join(artifactDir, 'SHA256SUMS'));
  return { artifactDir, materials: material.manifest };
}

async function main(argv) {
  const target = targetArg(argv);
  const result = await packageTarget(target, {
    allowDirty: argv.includes('--allow-dirty'),
    releaseTag: argv
      .find((arg) => arg.startsWith('--release-tag='))
      ?.slice('--release-tag='.length),
  });
  console.log(JSON.stringify(result, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  await main(process.argv.slice(2)).catch((error) => {
    console.error(error.stack || error.message);
    process.exitCode = 1;
  });
}
