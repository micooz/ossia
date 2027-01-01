import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

import { readLock } from '../engine/engine.mjs';
import {
  APP_BUNDLE,
  APP_VERSION,
  BUILD_STAMP,
  ROOT,
  STARTER_MANIFEST,
  run,
  specFor,
} from './common.mjs';
import { windowsInstallerArgs, withWindowsInstallState } from './windows-install-state.mjs';
import { verifyWindowsImports, verifyWindowsRuntime } from './windows-runtime.mjs';

async function freePort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolve);
  });
  const port = server.address().port;
  await new Promise((resolve, reject) =>
    server.close((error) => (error ? reject(error) : resolve())),
  );
  return port;
}

function wait(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function processExit(child) {
  return new Promise((resolve) => {
    if (child.exitCode !== null || child.signalCode !== null) resolve();
    else child.once('exit', resolve);
  });
}

async function terminate(child) {
  if (!child || child.exitCode !== null || child.signalCode !== null) return;
  child.kill('SIGTERM');
  await Promise.race([processExit(child), wait(3000)]);
  if (child.exitCode === null && child.signalCode === null) {
    child.kill('SIGKILL');
    await Promise.race([processExit(child), wait(1000)]);
  }
}

async function waitFor(check, timeout = 30000) {
  const start = Date.now();
  while (Date.now() - start < timeout) {
    try {
      if (await check()) return;
    } catch {}
    await wait(200);
  }
  throw new Error('timed out waiting for packaged backend');
}

/** Wait for starter imports and previews while they continue making progress. */
export async function waitForStarterPreviews(
  baseUrl,
  starters,
  { fetcher = fetch, now = Date.now, pause = wait, timeout = 150_000, startupLog } = {},
) {
  const imported = new Set();
  const ready = new Set();
  let importJob;
  let importStarted;
  let lastProgress = now();
  while (ready.size < starters.length) {
    const response = await fetcher(`${baseUrl}/api/v1/library/scores?limit=200&offset=0`);
    if (!response.ok) throw new Error(`starter score list returned HTTP ${response.status}`);
    const page = await response.json();
    const documents = new Map(page.items.map((score) => [score.title, score.documentId]));
    for (const { title } of starters) {
      const documentId = documents.get(title);
      if (!documentId || ready.has(title)) continue;
      if (!imported.has(title)) {
        imported.add(title);
        lastProgress = now();
      }
      const previewResponse = await fetcher(
        `${baseUrl}/api/v1/library/scores/${encodeURIComponent(documentId)}/preview`,
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ retry: false }),
        },
      );
      if (!previewResponse.ok) {
        throw new Error(`starter preview ${title} returned HTTP ${previewResponse.status}`);
      }
      const preview = await previewResponse.json();
      if (preview.state === 'failed') {
        throw new Error(`starter preview ${title} failed: ${JSON.stringify(preview.error)}`);
      }
      if (preview.state === 'ready') {
        ready.add(title);
        lastProgress = now();
      }
    }
    if (ready.size === starters.length) return;
    const statusResponse = await fetcher(`${baseUrl}/api/v1/status`);
    if (!statusResponse.ok)
      throw new Error(`starter status returned HTTP ${statusResponse.status}`);
    const status = await statusResponse.json();
    const currentImport = status.jobs.find((job) => job.kind === 'import-request');
    if (importJob && currentImport?.jobId !== importJob) {
      const jobResponse = await fetcher(`${baseUrl}/api/v1/jobs/${encodeURIComponent(importJob)}`);
      if (!jobResponse.ok) throw new Error(`starter import returned HTTP ${jobResponse.status}`);
      const { job } = await jobResponse.json();
      if (job.state !== 'done') {
        throw new Error(`starter import ${job.state}: ${JSON.stringify(job.error)}`);
      }
      importJob = undefined;
      lastProgress = now();
    }
    if (currentImport && currentImport.jobId !== importJob) {
      importJob = currentImport.jobId;
      importStarted = now();
      lastProgress = now();
    }
    // Starter imports have their own ten-minute deadline in the backend.
    const stalled = importJob
      ? now() - importStarted >= 10 * 60_000
      : now() - lastProgress >= timeout;
    if (stalled) {
      const missing = starters.filter(({ title }) => !ready.has(title)).map(({ title }) => title);
      const startup =
        startupLog && fs.existsSync(startupLog) ? fs.readFileSync(startupLog, 'utf8').trim() : '';
      throw new Error(
        `timed out waiting for starter previews: ${missing.join(', ')}; import job: ${importJob ?? 'none'}` +
          (startup ? `\n${startup}` : ''),
      );
    }
    await pause(200);
  }
}

const EXECUTABLE_NAMES = new Set(['ossia', 'ossia.exe', 'ossia-desktop', 'ossia-desktop.exe']);

export function inspectPayload(root) {
  let executable;
  let resources;
  const pending = [root];
  while (pending.length) {
    const directory = pending.pop();
    const entries = fs.readdirSync(directory, { withFileTypes: true });
    if (
      !resources &&
      fs.existsSync(path.join(directory, 'engine/resources.json')) &&
      fs.existsSync(path.join(directory, 'ui/index.html'))
    ) {
      resources = directory;
    }
    for (const entry of entries) {
      const absolute = path.join(directory, entry.name);
      if (entry.isDirectory()) {
        pending.push(absolute);
      } else if (entry.isFile() && EXECUTABLE_NAMES.has(entry.name.toLowerCase())) {
        if (process.platform !== 'win32' && (fs.statSync(absolute).mode & 0o111) === 0) continue;
        executable = absolute;
      }
    }
  }
  if (!executable) throw new Error(`packaged executable not found under ${root}`);
  if (!resources) throw new Error(`packaged resources not found under ${root}`);
  for (const relative of [
    'engine/resources.json',
    'ui/index.html',
    'ui/audio/manifest.json',
    `docs/lilypond/${readLock().version}/manifest.json`,
  ]) {
    if (!fs.existsSync(path.join(resources, relative))) {
      throw new Error(`packaged resources are missing ${relative} under ${resources}`);
    }
  }
  const audio = path.join(resources, 'ui/audio');
  const catalog = JSON.parse(fs.readFileSync(path.join(audio, 'manifest.json'), 'utf8'));
  for (const [instrument, entry] of Object.entries(catalog.instruments)) {
    verifySampler(instrument, entry);
    for (const sample of entry.samples) {
      for (const format of ['ogg', 'mp3']) {
        const relative = sample[format];
        if (
          typeof relative !== 'string' ||
          path.isAbsolute(relative) ||
          relative.split('/').includes('..')
        ) {
          throw new Error(`invalid packaged ${instrument} sample path: ${relative}`);
        }
        if (instrument === 'piano' && !fs.existsSync(path.join(audio, relative))) {
          throw new Error(`packaged ${instrument} sample is missing: ${relative}`);
        }
      }
    }
  }
  return { executable, resources };
}

function verifySampler(instrument, bank) {
  if (!Array.isArray(bank.samples) || !bank.samples.length)
    throw new Error(`packaged audio has no ${instrument} samples`);
  const validMs = (ms) => Number.isInteger(ms) && ms >= 0 && ms <= 65535;
  if (
    ![undefined, 'nearest', 'exact'].includes(bank.mapping) ||
    (bank.oneShot !== undefined && typeof bank.oneShot !== 'boolean') ||
    (bank.gain !== undefined && (!Number.isFinite(bank.gain) || bank.gain <= 0)) ||
    (bank.releaseMs !== undefined && !validMs(bank.releaseMs)) ||
    (bank.chokeGroups !== undefined && !Array.isArray(bank.chokeGroups))
  )
    throw new Error(`invalid packaged ${instrument} playback settings`);

  const roots = Map.groupBy(bank.samples, (sample) => sample.pitch);
  for (const [pitch, samples] of roots) {
    if (!Number.isInteger(pitch) || pitch < 0 || pitch > 127)
      throw new Error(`invalid packaged ${instrument} pitch ${pitch}`);
    for (const { gain } of samples) {
      if (gain !== undefined && (!Number.isFinite(gain) || gain <= 0))
        throw new Error(`invalid packaged ${instrument} sample gain at MIDI key ${pitch}`);
    }
    if (bank.pianoVelocities !== undefined) {
      const centers = bank.pianoVelocities;
      const ordered = samples.toSorted((a, b) => a.minVelocity - b.minVelocity);
      if (
        instrument !== 'piano' ||
        !Array.isArray(centers) ||
        centers.length !== 3 ||
        ordered.length !== centers.length ||
        ordered.some(
          ({ minVelocity, maxVelocity, correlationToNext }, i) =>
            !Number.isInteger(centers[i]) ||
            !(minVelocity <= centers[i] && centers[i] <= maxVelocity) ||
            (i === ordered.length - 1
              ? correlationToNext !== undefined
              : !Number.isFinite(correlationToNext) ||
                correlationToNext < 0 ||
                correlationToNext > 1),
        )
      )
        throw new Error(`invalid packaged piano blend at MIDI key ${pitch}`);
    }
    const layers = Map.groupBy(samples, (sample) => sample.minVelocity);
    let next = 1;
    for (const [low, takes] of [...layers].sort(([a], [b]) => (a ?? 1) - (b ?? 1))) {
      const high = takes[0].maxVelocity;
      const plain = low === undefined && high === undefined;
      if (
        (!plain && (low !== next || !Number.isInteger(high) || high < low || high > 127)) ||
        (plain && layers.size !== 1) ||
        takes.some((sample) => sample.maxVelocity !== high) ||
        new Set(takes.map((sample) => sample.sourceFile ?? sample.ogg)).size !== takes.length
      )
        throw new Error(
          `invalid ${instrument} velocity layer or repeated take at MIDI key ${pitch}`,
        );
      next = (high ?? 127) + 1;
    }
    if (next !== 128)
      throw new Error(`incomplete ${instrument} velocity layers at MIDI key ${pitch}`);
  }

  // A root may trigger several groups but has only one choke envelope.
  const assigned = new Set();
  const knownKeys = (keys) =>
    Array.isArray(keys) && keys.length && keys.every((key) => roots.has(key));
  for (const { targets, triggers, fadeMs } of bank.chokeGroups ?? []) {
    if (
      !knownKeys(targets) ||
      !knownKeys(triggers) ||
      !validMs(fadeMs) ||
      targets.some((key) => assigned.has(key))
    )
      throw new Error(`invalid packaged ${instrument} choke group`);
    for (const key of targets) assigned.add(key);
  }
}

/** Check every bank's settings, take order, recordings and source notices against the shipped inputs. */
export function verifyAudioBanks(resources) {
  const source = path.join(ROOT, 'resources/audio');
  const audio = path.join(resources, 'ui/audio');
  const licenses = path.join(resources, 'licenses');
  const catalog = (dir) => JSON.parse(fs.readFileSync(path.join(dir, 'manifest.json'), 'utf8'));
  const packaged = catalog(audio);
  if (!isDeepStrictEqual(packaged, catalog(source))) {
    throw new Error('packaged audio catalog or take order does not match the source');
  }
  const checkFile = (directory, relative) => {
    const bytes = fs.readFileSync(path.join(directory, relative));
    if (!bytes.length || !bytes.equals(fs.readFileSync(path.join(source, relative)))) {
      throw new Error(`invalid packaged audio resource: ${relative}`);
    }
  };
  const credits = fs.readFileSync(path.join(licenses, 'THIRD-PARTY-NOTICES.md'), 'utf8');
  const allowed = new Set(['manifest.json', 'salamander/README']);
  for (const [id, bank] of Object.entries(packaged.instruments)) {
    for (const { author, licenseUrl, notice } of bank.sources ?? []) {
      if (!credits.includes(author) || !credits.includes(licenseUrl)) {
        throw new Error(`missing packaged audio credit for ${author}`);
      }

      checkFile(licenses, notice);
    }
    if (id !== 'piano') continue;
    for (const sample of bank.samples) {
      allowed.add(sample.ogg);
      allowed.add(sample.mp3);
      checkFile(audio, sample.ogg);
      checkFile(audio, sample.mp3);
    }
  }
  for (const file of fs.readdirSync(audio, { recursive: true })) {
    if (
      fs.statSync(path.join(audio, file)).isFile() &&
      !allowed.has(file.split(path.sep).join('/'))
    )
      throw new Error('unexpected bundled sound file: ' + file);
  }
}

async function verifyPayload(root, label, entry) {
  const { executable, resources } = inspectPayload(root);
  if (process.platform === 'win32') verifyWindowsImports(executable);
  verifyAudioBanks(resources);
  verifyMaterials(resources, entry, run('git', ['rev-parse', 'HEAD']).trim());
  const version = run(executable, ['--version']).trim();
  if (!version.includes(APP_VERSION)) {
    throw new Error(
      `${label} executable reports ${JSON.stringify(version)}, expected ${APP_VERSION}`,
    );
  }
  const inventory = JSON.parse(fs.readFileSync(path.join(resources, 'engine/resources.json')));
  if (inventory.engineBuildId !== entry.engineBuildId) {
    throw new Error(`${label} bundled engine does not match the lock`);
  }
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-smoke-home-'));
  try {
    const doctor = JSON.parse(run(executable, ['--home', home, 'doctor']));
    if (!doctor.engine?.ok) {
      throw new Error(`${label} doctor failed: ${JSON.stringify(doctor.engine)}`);
    }
    const port = await freePort();
    const startupLog = path.join(home, 'startup.log');
    const child = spawn(
      executable,
      ['--home', home, '--port', String(port), '--startup-log', startupLog, 'serve'],
      {
        stdio: ['ignore', 'ignore', 'inherit'],
        windowsHide: true,
      },
    );
    try {
      try {
        await waitFor(async () => {
          const response = await fetch(`http://127.0.0.1:${port}/`);
          return response.ok && (await response.text()).includes('Ossia');
        });
      } catch (error) {
        if (child.exitCode !== null) {
          throw new Error(`${label} backend exited with code ${child.exitCode}`);
        }
        throw error;
      }
      if (process.platform === 'win32') {
        const launcher = path.join(home, 'ossia.exe');
        verifyWindowsImports(launcher, { launcher: true });
        const report = JSON.parse(
          run(launcher, ['--home', home, 'doctor'], { cwd: home, shell: false }),
        );
        if (!report.engine?.ok)
          throw new Error(`${label} CLI launcher could not locate the engine`);
      }
      const status = JSON.parse(run(executable, ['--home', home, 'status']));
      if (!status.runtime?.webBaseUrl) throw new Error(`${label} status has no webBaseUrl`);
      const starters = JSON.parse(fs.readFileSync(STARTER_MANIFEST, 'utf8')).scores;
      await waitForStarterPreviews(`http://127.0.0.1:${port}`, starters, { startupLog });
    } finally {
      try {
        run(executable, ['--home', home, 'stop']);
      } catch {}
      await terminate(child);
    }
  } finally {
    fs.rmSync(home, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}

/** Verify that the installed payload contains its license and source information. */
export function verifyMaterials(resources, entry, commit) {
  const licenses = path.join(resources, 'licenses');
  for (const relative of [
    'Ossia-GPL-3.0-or-later.txt',
    'THIRD-PARTY-NOTICES.md',
    'SOURCE-MANIFEST.json',
    'BUILD-INFO.json',
    'engine',
    'documentation',
    'rust',
    'npm',
    'copisteria/LICENSE',
    'copisteria/NOTICE',
    'copisteria/MUSICOCR-LICENSE',
    'homr/LICENSE.upstream',
    'homr/LICENSE.OpenCV',
    'homr/NOTICE',
    'duet-inference-MIT.txt',
    'dettato-Apache-2.0.txt',
    'dettato-NOTICE.txt',
    'scnet-MIT.txt',
    'scnet-NOTICE.txt',
    'transkun-MIT.txt',
    'transkun-NOTICE.txt',
    'basic-pitch-Apache-2.0.txt',
    'basic-pitch-NOTICE.txt',
    'rosvot-MIT.txt',
    'rosvot-NOTICE.txt',
  ]) {
    if (!fs.existsSync(path.join(licenses, relative))) {
      throw new Error(`packaged license materials are missing ${relative}`);
    }
  }
  const manifest = JSON.parse(fs.readFileSync(path.join(licenses, 'SOURCE-MANIFEST.json'), 'utf8'));
  if (entry.target === 'mingw-x86_64') verifyWindowsRuntime(resources, manifest.windowsRuntime);
  const build = JSON.parse(fs.readFileSync(path.join(licenses, 'BUILD-INFO.json'), 'utf8'));
  if (
    build.commit !== commit ||
    manifest.source?.commit !== build.commit ||
    manifest.commit !== build.commit ||
    manifest.source?.tag !== build.buildStamp ||
    manifest.source?.url !== `https://github.com/micooz/ossia/archive/${build.commit}.tar.gz` ||
    manifest.appVersion !== APP_VERSION ||
    build.appVersion !== APP_VERSION ||
    build.buildStamp !== BUILD_STAMP ||
    manifest.target !== build.target ||
    build.engineBuildId !== entry.engineBuildId
  ) {
    throw new Error('packaged source and build information do not match');
  }
}

async function verifyDmg(dmgPath, entry) {
  const mount = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-dmg-'));
  try {
    run('hdiutil', ['attach', '-nobrowse', '-readonly', '-mountpoint', mount, dmgPath]);
    await verifyPayload(mount, 'DMG', entry);
  } finally {
    try {
      run('hdiutil', ['detach', mount, '-quiet', '-force']);
    } catch {}
    fs.rmSync(mount, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}

function temporaryDirectory(prefix) {
  const base = process.env.RUNNER_TEMP || os.tmpdir();
  const directory = fs.mkdtempSync(path.join(base, prefix));
  if (process.platform !== 'win32' || !/\s/.test(directory)) return directory;
  return fs.mkdtempSync(path.join(process.env.SystemDrive || 'C:', prefix));
}

function findFile(root, match) {
  const pending = [root];
  while (pending.length) {
    const directory = pending.pop();
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
      const absolute = path.join(directory, entry.name);
      if (entry.isDirectory()) pending.push(absolute);
      else if (entry.isFile() && match(entry.name)) return absolute;
    }
  }
}

async function installWindows(installer, root) {
  const result = spawnSync(installer, windowsInstallerArgs(root), {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    windowsHide: true,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`Windows installer failed (${result.status}): ${result.stderr.trim()}`);
  }
  await waitFor(() => inspectPayload(root));
}

async function uninstallWindows(root) {
  if (!fs.existsSync(root)) return;
  const uninstaller = findFile(root, (name) => /^uninstall.*\.exe$/i.test(name));
  if (uninstaller) {
    const result = spawnSync(uninstaller, ['/S'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
    });
    if (result.error) throw result.error;
    if (result.status !== 0) {
      throw new Error(`Windows uninstaller failed (${result.status}): ${result.stderr.trim()}`);
    }
  }
  await waitFor(() => !fs.existsSync(root), 10000).catch(() => {});
  fs.rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}

export async function verifyArtifacts(target, artifactDir, files, entry) {
  const spec = specFor(target);
  if (spec.platform === 'macos') {
    console.log('Verifying app bundle');
    await verifyPayload(path.join(artifactDir, APP_BUNDLE), 'app bundle', entry);
    const disk = files.find((file) => file.endsWith('.dmg'));
    console.log('Verifying DMG');
    await verifyDmg(disk, entry);
    const zip = files.find((file) => file.endsWith('.zip'));
    console.log('Verifying ZIP');
    const root = temporaryDirectory('ossia-zip-');
    try {
      run('ditto', ['-x', '-k', zip, root]);
      await verifyPayload(root, 'ZIP', entry);
    } finally {
      fs.rmSync(root, { recursive: true, force: true });
    }
    return;
  }
  if (spec.platform === 'windows') {
    const installer = files.find((file) => file.endsWith('.exe'));
    const root = temporaryDirectory('ossia-install-');
    const config = JSON.parse(
      fs.readFileSync(path.join(ROOT, 'packages/desktop/src-tauri/tauri.conf.json'), 'utf8'),
    );
    const productName = config.productName;
    const manufacturer = config.bundle?.publisher;
    if (!productName || !manufacturer) {
      throw new Error('Windows packaging requires productName and bundle.publisher');
    }
    await withWindowsInstallState({ productName, manufacturer, websiteImport: true }, async () => {
      try {
        // Simulate an overlay install over an older LilyPond distribution.
        const engine = path.join(root, 'engine');
        fs.mkdirSync(path.join(engine, 'bin'), { recursive: true });
        fs.writeFileSync(path.join(engine, 'resources.json'), '{}');
        fs.writeFileSync(path.join(engine, 'bin/lilypond.exe'), '');
        const obsolete = [
          'engine/share/lilypond/old/obsolete.ly',
          'docs/lilypond/old/index.sqlite',
          'licenses/engine/lilypond-old.COPYING',
          'licenses/engine/ossia-patches/obsolete.patch',
        ];
        for (const relative of obsolete) {
          const file = path.join(root, relative);
          fs.mkdirSync(path.dirname(file), { recursive: true });
          fs.writeFileSync(file, '');
        }
        await installWindows(installer, root);
        for (const relative of obsolete) {
          if (fs.existsSync(path.join(root, relative))) {
            throw new Error(`Windows installer left a stale file: ${relative}`);
          }
        }
        await verifyPayload(root, 'Windows installer', entry);
      } finally {
        await uninstallWindows(root);
      }
    });
    return;
  }
  throw new Error(`unsupported package platform: ${spec.platform}`);
}
