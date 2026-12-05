import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { resolveBuildStamp } from '../release/version.mjs';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export let APP_VERSION = JSON.parse(
  fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'),
).version;
export let BUILD_STAMP = resolveBuildStamp(APP_VERSION, process.env.OSSIA_BUILD_STAMP);
export const APP_BUNDLE = 'Ossia.app';
export const STARTER_MANIFEST = path.join(
  ROOT,
  'packages/ossia-backend/resources/starter/manifest.json',
);
process.env.OSSIA_BUILD_STAMP = BUILD_STAMP;
const TARGETS = {
  'darwin-arm64': {
    triple: 'aarch64-apple-darwin',
    bundles: ['app'],
    platform: 'macos',
    artifact: 'macos-arm64',
  },
  'darwin-x86_64': {
    triple: 'x86_64-apple-darwin',
    bundles: ['app'],
    platform: 'macos',
    artifact: 'macos-x86_64',
  },
  'mingw-x86_64': {
    triple: 'x86_64-pc-windows-msvc',
    bundles: ['nsis'],
    platform: 'windows',
    artifact: 'windows-x86_64',
  },
};

export function specFor(target) {
  const spec = TARGETS[target];
  if (!spec) throw new Error(`unsupported package target: ${target}`);
  return spec;
}

/** Bundle output directories Tauri populates for one package target. */
export function bundleOutputDirectories(root, target) {
  const spec = specFor(target);
  const bundleRoot = path.join(root, 'target', spec.triple, 'release/bundle');
  return spec.bundles.map((bundle) => path.join(bundleRoot, bundle === 'app' ? 'macos' : bundle));
}

/** Remove previous bundles so stale installers cannot be collected. */
export function clearBundleOutputs(root, target) {
  for (const directory of bundleOutputDirectories(root, target)) {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}

export function assertBuildable(target, lock) {
  const entry = lock.targets ? lock.targets[target] : lock;
  if (!entry) throw new Error(`engine target is not locked: ${target}`);
  if (entry.target && entry.target !== target) throw new Error(`engine target mismatch: ${target}`);
  if (!entry.archive) {
    throw new Error(
      `${target} has no built engine archive; build and lock the native engine before packaging`,
    );
  }
  return entry;
}

export function targetArg(argv) {
  return argv.find((arg) => arg.startsWith('--target='))?.slice('--target='.length) ?? hostTarget();
}

export function hostTarget() {
  const target = `${process.platform === 'win32' ? 'mingw' : process.platform}-${process.arch === 'x64' ? 'x86_64' : process.arch}`;
  if (!TARGETS[target]) throw new Error(`unsupported host target: ${target}`);
  return target;
}

export function run(command, args, options = {}) {
  return execFileSync(command, args, {
    cwd: ROOT,
    shell: process.platform === 'win32',
    stdio: ['ignore', 'pipe', 'pipe'],
    encoding: 'utf8',
    maxBuffer: 64 << 20,
    ...options,
  });
}

function clean(root) {
  return run('git', ['status', '--porcelain', '--untracked-files=all'], { cwd: root });
}

/** Require the build to use the committed sources. */
export function assertClean(root = ROOT) {
  const status = clean(root);
  if (status.trim()) {
    throw new Error('packaging requires a clean working tree so the commit matches the app');
  }
}

export function setBuildVersion(version, stamp) {
  APP_VERSION = version;
  BUILD_STAMP = stamp;
  process.env.OSSIA_BUILD_STAMP = stamp;
}
