import fs from 'node:fs';
import path from 'node:path';

import { APP_VERSION, BUILD_STAMP, ROOT, run, specFor } from './common.mjs';
import { windowsRuntimeIdentity } from './windows-runtime.mjs';

function licenseFiles(dir) {
  if (!fs.existsSync(dir)) return [];
  return fs
    .readdirSync(dir)
    .filter((name) => /^(licen[cs]e|copying|notice|copyright)/i.test(name))
    .filter((name) => fs.statSync(path.join(dir, name)).isFile())
    .sort();
}

function copyLicenseFiles(source, destination) {
  const files = licenseFiles(source);
  fs.mkdirSync(destination, { recursive: true });
  for (const name of files) fs.copyFileSync(path.join(source, name), path.join(destination, name));
  return files;
}

/** Resolve the runtime dependencies included in the desktop executable. */
export function rustDependencies(triple) {
  const metadata = JSON.parse(run('cargo', ['metadata', '--locked', '--format-version', '1']));
  const byName = new Map();
  for (const pkg of metadata.packages) byName.set(`${pkg.name}@${pkg.version}`, pkg);
  const tree = run('cargo', [
    'tree',
    '--locked',
    '-p',
    'ossia-desktop',
    '-e',
    'normal',
    '--target',
    triple,
    '--prefix',
    'none',
    '--format',
    '{p}',
  ]);
  const seen = new Set();
  const result = [];
  for (const line of tree.split(/\r?\n/)) {
    const match = line.trim().match(/^(\S+) v(\S+)/);
    if (!match) continue;
    const key = `${match[1]}@${match[2]}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const pkg = byName.get(key);
    if (pkg) result.push(pkg);
  }
  return result;
}

/** Copy each Rust dependency's local license and attribution materials. */
export function collectRustLicenses(packages, destination) {
  const entries = [];
  for (const pkg of packages) {
    const directory = path.join(destination, `${pkg.name}@${pkg.version}`);
    const manifestDir = path.dirname(pkg.manifest_path);
    const files = licenseFiles(manifestDir).map((name) => path.join(manifestDir, name));
    if (pkg.name === 'hayro-font') files.push(path.join(manifestDir, 'assets', 'LICENSE_FOXIT'));
    if (pkg.name === 'hayro-cmap') files.push(path.join(manifestDir, 'assets', 'LICENSE.txt'));
    if (pkg.license_file) {
      const declared = path.resolve(manifestDir, pkg.license_file);
      if (fs.existsSync(declared)) files.push(declared);
    }
    const uniqueFiles = [...new Set(files)].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    if (uniqueFiles.length) {
      fs.mkdirSync(directory, { recursive: true });
      for (const file of uniqueFiles)
        fs.copyFileSync(file, path.join(directory, path.basename(file)));
    }
    entries.push({
      name: pkg.name,
      version: pkg.version,
      license: pkg.license,
      repository: pkg.repository ?? pkg.homepage ?? null,
      source: pkg.source,
      licenseFiles: uniqueFiles.map((file) =>
        path
          .relative(destination, path.join(directory, path.basename(file)))
          .split(path.sep)
          .join('/'),
      ),
      missingLicenseText: !uniqueFiles.some(
        (file) =>
          /^(licen[cs]e|copying)/i.test(path.basename(file)) ||
          (pkg.license_file && file === path.resolve(manifestDir, pkg.license_file)),
      ),
    });
  }
  return entries;
}

/** Copy npm dependency licenses without recording local installation paths. */
export function collectNpmLicenses(
  destination,
  groups = JSON.parse(run('pnpm', ['licenses', 'list', '--prod', '--json'])),
) {
  const entries = [];
  for (const [license, packages] of Object.entries(groups)) {
    for (const pkg of packages) {
      for (const packagePath of pkg.paths ?? []) {
        const directory = path.join(
          destination,
          `${pkg.name}@${pkg.versions?.join(',') || 'unknown'}`,
        );
        const files = copyLicenseFiles(packagePath, directory);
        entries.push({
          name: pkg.name,
          versions: pkg.versions ?? [],
          license,
          source: pkg.homepage ?? null,
          licenseFiles: files,
          missingLicenseText: files.length === 0,
        });
      }
    }
  }
  const tauriApi = path.join(ROOT, 'packages/desktop/node_modules/@tauri-apps/api');
  if (!entries.some((entry) => entry.name === '@tauri-apps/api')) {
    const packageJson = JSON.parse(fs.readFileSync(path.join(tauriApi, 'package.json'), 'utf8'));
    const directory = path.join(destination, `${packageJson.name}@${packageJson.version}`);
    const files = copyLicenseFiles(tauriApi, directory);
    entries.push({
      name: packageJson.name,
      versions: [packageJson.version],
      license: packageJson.license,
      source: packageJson.homepage ?? null,
      licenseFiles: files,
      missingLicenseText: files.length === 0,
    });
  }
  return entries;
}

/** Bundle source notices for every bank, retaining the original attribution fields. */
export function collectAudioLicenses(audio, licenses) {
  const { instruments } = JSON.parse(fs.readFileSync(path.join(audio, 'manifest.json'), 'utf8'));
  return Object.entries(instruments).map(([id, bank]) => {
    const { name, source, author, attribution, license, licenseUrl, processing, sources } = bank;
    for (const { notice } of sources ?? []) {
      if (!notice || path.isAbsolute(notice) || notice.split(/[\\/]/).includes('..'))
        throw new Error(`invalid audio notice path for ${id}`);
      const destination = path.join(licenses, notice);
      fs.mkdirSync(path.dirname(destination), { recursive: true });
      fs.copyFileSync(path.join(audio, notice), destination);
    }
    return { id, name, source, author, attribution, license, licenseUrl, processing, sources };
  });
}

function notices(manifest) {
  const lines = [
    '# Third-party notices',
    '',
    `Ossia ${manifest.appVersion} (${manifest.target})`,
    '',
    'The LilyPond engine and its complete license tree are included under `licenses/engine/`.',
    'Offline LilyPond manuals and their original notices are included under `docs/` and `licenses/documentation/`.',
    'Ossia itself is GPL-3.0-or-later; the full license text is `licenses/Ossia-GPL-3.0-or-later.txt`.',
    'Audio sample sources, licenses and processing are recorded in `ui/audio/manifest.json`.',
    '',
  ];
  if (manifest.target === 'mingw-x86_64') {
    lines.push(
      'The Windows package includes Microsoft Visual C++ x64 runtime libraries from the Visual Studio Redistributable.',
      '',
    );
  }
  for (const bank of manifest.sampleLibraries) {
    const title = bank.source ? `[${bank.name}](${bank.source})` : bank.name;
    const credit = bank.author ? ` by ${bank.author}` : '';
    lines.push(
      `${title}${credit} ([${bank.license}](${bank.licenseUrl})). ${bank.processing}`,
      ...(bank.attribution ? [bank.attribution] : []),
      ...(bank.sources ?? []).map(
        (source) =>
          `- [${source.name}](${source.source}) by ${source.author}. [${source.license}](${source.licenseUrl}). See \`licenses/${source.notice}\`.`,
      ),
      '',
    );
  }
  lines.push(
    'MobiMML Piano uses an ONNX conversion of High-resolution Piano Transcription by Qiuqiang Kong and collaborators (https://doi.org/10.5281/zenodo.4034264); the checkpoint is distributed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/).',
    'The Rust decoder adapts the MIT-licensed piano_transcription_inference; its license is included as `licenses/mobimml-piano-inference-MIT.txt`.',
    'The Dettato adapter derives from KobiMusic Dettato. See `licenses/dettato-Apache-2.0.txt` and `licenses/dettato-NOTICE.txt`.',
    'The SCNet adapter derives from starrytong/SCNet and ZFTurbo/Music-Source-Separation-Training. See `licenses/scnet-MIT.txt` and `licenses/scnet-NOTICE.txt`.',
    'The Transkun adapter derives from Yujia-Yan/Transkun. See `licenses/transkun-MIT.txt` and `licenses/transkun-NOTICE.txt`.',
    'The Basic Pitch adapter derives from spotify/basic-pitch. See `licenses/basic-pitch-Apache-2.0.txt` and `licenses/basic-pitch-NOTICE.txt`.',
    'The ROSVOT adapter derives from RickyL-2000/ROSVOT. See `licenses/rosvot-MIT.txt` and `licenses/rosvot-NOTICE.txt`.',
    'The DuET adapter derives from the MIT-licensed DuET inference implementation; its license is included as `licenses/duet-inference-MIT.txt`. DuET model weights have separate terms.',
    'The optical music recognition implementation adapts Copisteria by KobiMusic (https://github.com/kobimusic/copisteria, Apache-2.0) and the MusicOCR port (https://github.com/pauldubois98/OpticalMusicRecognition, MIT); their licenses and notices are included under `licenses/copisteria/`.',
    'LilyPond source migration adapts GNU LilyPond convert-ly (GPL-3.0-or-later). See licenses/convert-ly-NOTICE.txt.',
    'The MusicXML converter adapts music21-rs (https://github.com/micooz/music21-rs) and music21; their AGPL and BSD licenses are included under licenses/rust/ossia-musicxml2ly@<version>/.',
    'The homr recognition pipeline adapts homr-rs (https://github.com/pzfreo/homr-rs, AGPL-3.0-only) and homr (https://github.com/liebharc/homr, AGPL-3.0). Model weights are also offered under CC BY-SA 4.0 by the homr contributors (https://github.com/liebharc/homr/blob/main/LICENSE_WEIGHTS.md); training data terms are described at https://github.com/liebharc/homr/blob/v0.7.1/LICENSE_FAQ.md.',
    '',
  );
  const groups = new Map();
  for (const dep of manifest.npmDependencies) {
    const key = dep.license || 'unknown';
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(`- ${dep.name} ${dep.versions.join(', ')} (npm)`);
  }
  for (const dep of manifest.rustDependencies) {
    const key = dep.license || 'unknown';
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(`- ${dep.name} ${dep.version} (Rust)`);
  }
  for (const [license, packages] of [...groups.entries()].sort(([a], [b]) => a.localeCompare(b))) {
    lines.push(`## ${license}`, '');
    lines.push(...packages.sort(), '');
  }
  const missing = [
    ...manifest.npmDependencies.filter((dep) => dep.missingLicenseText),
    ...manifest.rustDependencies.filter((dep) => dep.missingLicenseText),
  ];
  if (missing.length) {
    lines.push('## Missing local license text', '');
    lines.push(
      'A local license file was not identified automatically for these packages. Check any included notices and their sources in `SOURCE-MANIFEST.json`.',
      '',
    );
    for (const dep of missing) lines.push(`- ${dep.name} (${dep.license || 'unknown'})`);
    lines.push('');
  }
  return `${lines.join('\n')}\n`;
}

export function materials(stage, target, entry) {
  const destination = path.join(stage, 'materials');
  const licenses = path.join(destination, 'licenses');
  fs.mkdirSync(licenses, { recursive: true });
  fs.copyFileSync(path.join(ROOT, 'LICENSE'), path.join(licenses, 'Ossia-GPL-3.0-or-later.txt'));
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/mobimml_piano/UPSTREAM-LICENSE'),
    path.join(licenses, 'mobimml-piano-inference-MIT.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/duet/LICENSE.upstream'),
    path.join(licenses, 'duet-inference-MIT.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/dettato/LICENSE.upstream'),
    path.join(licenses, 'dettato-Apache-2.0.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/dettato/NOTICE'),
    path.join(licenses, 'dettato-NOTICE.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/scnet/LICENSE.upstream'),
    path.join(licenses, 'scnet-MIT.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/scnet/NOTICE'),
    path.join(licenses, 'scnet-NOTICE.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/transkun/LICENSE.upstream'),
    path.join(licenses, 'transkun-MIT.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/transkun/NOTICE'),
    path.join(licenses, 'transkun-NOTICE.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/basic_pitch/LICENSE.upstream'),
    path.join(licenses, 'basic-pitch-Apache-2.0.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/basic_pitch/NOTICE'),
    path.join(licenses, 'basic-pitch-NOTICE.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/rosvot/LICENSE.upstream'),
    path.join(licenses, 'rosvot-MIT.txt'),
  );
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-models/src/rosvot/NOTICE'),
    path.join(licenses, 'rosvot-NOTICE.txt'),
  );
  const copisteria = path.join(licenses, 'copisteria');
  fs.mkdirSync(copisteria, { recursive: true });
  for (const name of ['LICENSE', 'NOTICE', 'MUSICOCR-LICENSE']) {
    fs.copyFileSync(
      path.join(ROOT, 'packages/ossia-models/src/copisteria', name),
      path.join(copisteria, name),
    );
  }
  const homr = path.join(licenses, 'homr');
  fs.mkdirSync(homr, { recursive: true });
  for (const name of ['LICENSE.upstream', 'LICENSE.OpenCV', 'NOTICE']) {
    fs.copyFileSync(path.join(ROOT, 'packages/ossia-models/src/homr', name), path.join(homr, name));
  }
  fs.copyFileSync(
    path.join(ROOT, 'packages/ossia-convert-ly/NOTICE'),
    path.join(licenses, 'convert-ly-NOTICE.txt'),
  );
  const engineLicenses = path.join(licenses, 'engine');
  fs.mkdirSync(engineLicenses, { recursive: true });
  fs.cpSync(
    path.join(ROOT, 'vendor/lilypond', `${entry.version}-${target}`, 'licenses'),
    engineLicenses,
    {
      recursive: true,
    },
  );
  const rustPackages = rustDependencies(specFor(target).triple);
  const rust = collectRustLicenses(
    rustPackages.filter((pkg) => pkg.source !== null || pkg.name === 'ossia-musicxml2ly'),
    path.join(licenses, 'rust'),
  );
  const workspacePackages = rustPackages
    .filter((pkg) => pkg.source === null)
    .map((pkg) => ({ name: pkg.name, version: pkg.version }));
  const npm = collectNpmLicenses(path.join(licenses, 'npm'));
  const engineLock = JSON.parse(fs.readFileSync(path.join(ROOT, 'vendor/ENGINE.lock'), 'utf8'));
  const engineSource = engineLock.targets[target]?.source ?? null;
  const documentation = JSON.parse(fs.readFileSync(path.join(ROOT, 'vendor/DOCS.lock'), 'utf8'));
  const docsRoot = path.join(ROOT, 'vendor/docs/lilypond', entry.version);
  const docsManifest = JSON.parse(fs.readFileSync(path.join(docsRoot, 'manifest.json'), 'utf8'));
  if (
    documentation.version !== entry.version ||
    docsManifest.archiveSha256 !== documentation.sha256
  )
    throw new Error('documentation does not match the packaged engine');
  const docsLicenses = path.join(licenses, 'documentation');
  fs.mkdirSync(docsLicenses, { recursive: true });
  for (const file of fs.readdirSync(path.join(docsRoot, 'notices')))
    fs.copyFileSync(path.join(docsRoot, 'notices', file), path.join(docsLicenses, file));
  const commit = run('git', ['rev-parse', 'HEAD']).trim();
  const audio = path.join(ROOT, 'resources/audio');
  const manifest = {
    ...(target === 'mingw-x86_64' && { windowsRuntime: windowsRuntimeIdentity() }),
    sampleLibraries: collectAudioLicenses(audio, licenses),
    documentation: { ...documentation, contentHash: docsManifest.contentHash },
    schemaVersion: 2,
    appVersion: APP_VERSION,
    target,
    commit,
    engine: {
      version: entry.version,
      engineBuildId: entry.engineBuildId,
      archive: entry.archive,
      patches: engineLock.patches,
      source: engineSource ?? null,
    },
    source: {
      tag: BUILD_STAMP,
      commit,
      url: `https://github.com/micooz/ossia/archive/${commit}.tar.gz`,
    },
    workspacePackages,
    rustDependencies: rust,
    npmDependencies: npm,
    sourceReferences: [
      `LilyPond ${entry.version} engine archives are referenced by checksum in vendor/ENGINE.lock.`,
      'The locked LilyPond patches are included under licenses/engine/ossia-patches/.',
      'Rust registry sources are identified by cargo metadata and copied license files where available.',
      'The MusicXML converter includes code derived from music21-rs and music21; their licenses are included with the converter.',
      'npm production sources are identified by pnpm licenses list.',
    ],
  };
  const manifestPath = path.join(destination, 'SOURCE-MANIFEST.json');
  fs.writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
  fs.writeFileSync(path.join(destination, 'THIRD-PARTY-NOTICES.md'), notices(manifest));
  fs.copyFileSync(manifestPath, path.join(licenses, 'SOURCE-MANIFEST.json'));
  fs.copyFileSync(
    path.join(destination, 'THIRD-PARTY-NOTICES.md'),
    path.join(licenses, 'THIRD-PARTY-NOTICES.md'),
  );
  fs.writeFileSync(
    path.join(licenses, 'BUILD-INFO.json'),
    `${JSON.stringify({ schemaVersion: 1, appVersion: APP_VERSION, buildStamp: BUILD_STAMP, target, triple: specFor(target).triple, commit, engineBuildId: entry.engineBuildId }, null, 2)}\n`,
  );
  return { destination, licenses, manifest };
}
