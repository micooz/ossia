import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test } from 'vite-plus/test';

import { readLock } from '../../../scripts/engine/engine.mjs';
import { APP_VERSION, BUILD_STAMP, setBuildVersion } from '../../../scripts/package/common.mjs';
import {
  inspectPayload,
  verifyMaterials,
  verifyAudioBanks,
  waitForStarterPreviews,
} from '../../../scripts/package/verify.mjs';

function temporaryRoot() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-package-test-'));
}

function writePayload(root, executable) {
  fs.mkdirSync(path.join(root, 'engine'), { recursive: true });
  fs.writeFileSync(path.join(root, 'engine/resources.json'), '{}');
  fs.mkdirSync(path.join(root, 'ui'), { recursive: true });
  fs.writeFileSync(path.join(root, 'ui/index.html'), '<html></html>');
  fs.mkdirSync(path.join(root, 'ui/audio'), { recursive: true });
  fs.writeFileSync(
    path.join(root, 'ui/audio/manifest.json'),
    JSON.stringify({
      instruments: { piano: { samples: [{ pitch: 60, ogg: 'test.ogg', mp3: 'test.mp3' }] } },
    }),
  );
  fs.writeFileSync(path.join(root, 'ui/audio/test.ogg'), 'sample');
  fs.writeFileSync(path.join(root, 'ui/audio/test.mp3'), 'sample');
  const docs = path.join(root, 'docs/lilypond', readLock().version);
  fs.mkdirSync(docs, { recursive: true });
  fs.writeFileSync(path.join(docs, 'manifest.json'), '{}');
  fs.mkdirSync(path.dirname(executable), { recursive: true });
  fs.writeFileSync(executable, '');
  fs.chmodSync(executable, 0o755);
}

test('starter preview verification tracks progress and reports failures', async () => {
  let time = 0;
  let round = 0;
  const scores = [{ title: 'First' }, { title: 'Second' }];
  const response = (value) => ({ ok: true, json: async () => value });
  const fetcher = async (url) => {
    if (url.endsWith('/status')) return response({ jobs: [] });
    if (url.includes('/scores?')) {
      round += 1;
      return response({
        items:
          round < 2
            ? []
            : [
                { title: 'First', documentId: '1' },
                ...(round >= 4 ? [{ title: 'Second', documentId: '2' }] : []),
              ],
      });
    }
    return response({ state: 'ready' });
  };
  await waitForStarterPreviews('http://localhost', scores, {
    fetcher,
    now: () => time,
    pause: async () => {
      time += 60;
    },
    timeout: 100,
  });
  assert.ok(time > 100);

  await assert.rejects(
    waitForStarterPreviews('http://localhost', scores, {
      fetcher: async (url) =>
        url.includes('/scores?')
          ? response({ items: [{ title: 'First', documentId: '1' }] })
          : response({ state: 'failed', error: { message: 'compile failed' } }),
      now: () => 0,
      pause: async () => {},
      timeout: 100,
    }),
    /First.*compile failed/,
  );

  time = 0;
  await assert.rejects(
    waitForStarterPreviews('http://localhost', scores, {
      fetcher: async (url) => response(url.endsWith('/status') ? { jobs: [] } : { items: [] }),
      now: () => time,
      pause: async () => {
        time += 60;
      },
      timeout: 100,
    }),
    /timed out.*First, Second/,
  );
});

test('starter timeouts report startup errors even when no import job was observed', async ({
  onTestFinished,
}) => {
  const root = temporaryRoot();
  onTestFinished(() => fs.rmSync(root, { recursive: true, force: true }));
  const startupLog = path.join(root, 'startup.log');
  fs.writeFileSync(startupLog, 'ossia: cannot import starter scores: missing input\n');
  await assert.rejects(
    waitForStarterPreviews('http://localhost', [{ title: 'First' }], {
      fetcher: async () => ({ ok: true, json: async () => ({ items: [], jobs: [] }) }),
      timeout: 0,
      startupLog,
    }),
    /timed out.*First.*import job: none.*missing input/s,
  );
});

test('starter verification follows active imports and reports their errors', async () => {
  let time = 0;
  let statusCount = 0;
  const response = (value) => ({ ok: true, json: async () => value });
  await assert.rejects(
    waitForStarterPreviews('http://localhost', [{ title: 'Long score' }], {
      fetcher: async (url) => {
        if (url.endsWith('/status')) {
          statusCount += 1;
          return response({
            jobs: statusCount < 4 ? [{ kind: 'import-request', jobId: 'job1' }] : [],
          });
        }
        if (url.includes('/jobs/')) {
          return response({ job: { state: 'error', error: { message: 'import failed' } } });
        }
        return response({ items: [] });
      },
      now: () => time,
      pause: async () => {
        time += 60;
      },
      timeout: 100,
    }),
    /import error.*import failed/,
  );
  assert.ok(time > 100);
});

test('installed materials identify the matching source and build', () => {
  const root = temporaryRoot();
  try {
    const licenses = path.join(root, 'licenses');
    for (const directory of ['engine', 'documentation', 'rust', 'npm']) {
      fs.mkdirSync(path.join(licenses, directory), { recursive: true });
    }
    fs.mkdirSync(path.join(licenses, 'copisteria'));
    for (const file of ['LICENSE', 'NOTICE', 'MUSICOCR-LICENSE']) {
      fs.writeFileSync(path.join(licenses, 'copisteria', file), 'notice');
    }
    fs.mkdirSync(path.join(licenses, 'homr'));
    for (const file of ['LICENSE.upstream', 'LICENSE.OpenCV', 'NOTICE']) {
      fs.writeFileSync(path.join(licenses, 'homr', file), 'notice');
    }
    for (const file of [
      'Ossia-GPL-3.0-or-later.txt',
      'THIRD-PARTY-NOTICES.md',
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
      fs.writeFileSync(path.join(licenses, file), 'notice');
    }
    const version = JSON.parse(fs.readFileSync('package.json', 'utf8')).version;
    const commit = 'a'.repeat(40);
    const build = {
      appVersion: version,
      buildStamp: `v${version}`,
      target: 'test',
      commit,
      engineBuildId: 'engine',
    };
    const manifest = {
      appVersion: version,
      target: 'test',
      commit,
      source: {
        tag: build.buildStamp,
        commit,
        url: `https://github.com/micooz/ossia/archive/${commit}.tar.gz`,
      },
    };
    fs.writeFileSync(path.join(licenses, 'BUILD-INFO.json'), JSON.stringify(build));
    fs.writeFileSync(path.join(licenses, 'SOURCE-MANIFEST.json'), JSON.stringify(manifest));
    assert.doesNotThrow(() => verifyMaterials(root, { engineBuildId: 'engine' }, commit));
    fs.rmSync(path.join(licenses, 'copisteria', 'NOTICE'));
    assert.throws(
      () => verifyMaterials(root, { engineBuildId: 'engine' }, commit),
      /copisteria\/NOTICE/,
    );
    fs.writeFileSync(path.join(licenses, 'copisteria', 'NOTICE'), 'notice');
    const originalVersion = APP_VERSION;
    const originalStamp = BUILD_STAMP;
    try {
      setBuildVersion('9.9.9', 'v9.9.9');
      build.appVersion = '9.9.9';
      build.buildStamp = 'v9.9.9';
      manifest.appVersion = '9.9.9';
      manifest.source.tag = 'v9.9.9';
      fs.writeFileSync(path.join(licenses, 'BUILD-INFO.json'), JSON.stringify(build));
      fs.writeFileSync(path.join(licenses, 'SOURCE-MANIFEST.json'), JSON.stringify(manifest));
      assert.doesNotThrow(() => verifyMaterials(root, { engineBuildId: 'engine' }, commit));
    } finally {
      setBuildVersion(originalVersion, originalStamp);
    }
    fs.rmSync(path.join(licenses, 'THIRD-PARTY-NOTICES.md'));
    assert.throws(
      () => verifyMaterials(root, { engineBuildId: 'engine' }, commit),
      /THIRD-PARTY-NOTICES/,
    );
    fs.writeFileSync(path.join(licenses, 'THIRD-PARTY-NOTICES.md'), 'notice');
    manifest.source.commit = 'different';
    fs.writeFileSync(path.join(licenses, 'SOURCE-MANIFEST.json'), JSON.stringify(manifest));
    assert.throws(() => verifyMaterials(root, { engineBuildId: 'engine' }, commit), /do not match/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('payload inspection rejects missing audio samples', () => {
  const root = temporaryRoot();
  try {
    writePayload(root, path.join(root, 'ossia'));
    fs.rmSync(path.join(root, 'ui/audio/test.mp3'));
    assert.throws(() => inspectPayload(root), /piano sample is missing: test.mp3/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('payload inspection accepts macOS and Windows install layouts', () => {
  const root = temporaryRoot();
  try {
    const macResources = path.join(root, 'mac/Ossia.app/Contents/Resources');
    const macExecutable = path.join(root, 'mac/Ossia.app/Contents/MacOS/ossia');
    writePayload(macResources, macExecutable);
    assert.deepEqual(inspectPayload(path.join(root, 'mac')), {
      executable: macExecutable,
      resources: macResources,
    });

    const windowsRoot = path.join(root, 'windows');
    const windowsExecutable = path.join(windowsRoot, 'ossia.exe');
    writePayload(windowsRoot, windowsExecutable);
    assert.deepEqual(inspectPayload(windowsRoot), {
      executable: windowsExecutable,
      resources: windowsRoot,
    });
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('payload inspection rejects a package without documentation', () => {
  const root = temporaryRoot();
  try {
    const resources = path.join(root, 'Ossia');
    const executable = path.join(resources, 'ossia');
    writePayload(resources, executable);
    fs.rmSync(path.join(resources, 'docs'), { recursive: true });
    assert.throws(() => inspectPayload(root), /missing docs\/lilypond/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('payload inspection validates sampler settings for arbitrary banks', () => {
  const root = temporaryRoot();
  try {
    writePayload(root, path.join(root, 'ossia'));
    const sample = { pitch: 60, ogg: 'test.ogg', mp3: 'test.mp3' };
    const group = { targets: [60], triggers: [62], fadeMs: 27 };
    const inspect = (changes) => {
      const strings = {
        mapping: 'nearest',
        oneShot: false,
        releaseMs: 140,
        chokeGroups: [group],
        samples: [
          { ...sample, minVelocity: 1, maxVelocity: 64 },
          { ...sample, minVelocity: 65, maxVelocity: 127 },
          { ...sample, pitch: 62 },
        ],
        ...changes,
      };
      fs.writeFileSync(
        path.join(root, 'ui/audio/manifest.json'),
        JSON.stringify({ instruments: { strings } }),
      );
      inspectPayload(root);
    };
    inspect({});
    inspect({ mapping: 'exact', oneShot: true });
    inspect({
      samples: [
        { ...sample, gain: 1.15 },
        { ...sample, pitch: 62, gain: 0.85 },
      ],
    });
    for (const gain of [0, -0.01, null, '1.1']) {
      assert.throws(
        () =>
          inspect({
            samples: [
              { ...sample, gain },
              { ...sample, pitch: 62 },
            ],
          }),
        /strings sample gain/,
      );
    }
    for (const changes of [
      { mapping: 'approximate' },
      { releaseMs: -1 },
      { oneShot: 'yes' },
      { gain: 0 },
    ])
      assert.throws(() => inspect(changes), /strings playback settings/);
    for (const changes of [{ triggers: [61] }, { targets: [] }, { fadeMs: -1 }])
      assert.throws(
        () => inspect({ chokeGroups: [{ ...group, ...changes }] }),
        /strings choke group/,
      );
    assert.throws(() => inspect({ chokeGroups: [group, group] }), /strings choke group/);
    for (const samples of [
      [sample, sample],
      [{ ...sample, minVelocity: 1, maxVelocity: 90 }],
      [
        { ...sample, minVelocity: 1, maxVelocity: 64 },
        { ...sample, minVelocity: 66, maxVelocity: 127 },
      ],
      [
        { ...sample, minVelocity: 1, maxVelocity: 65 },
        { ...sample, minVelocity: 65, maxVelocity: 127 },
      ],
      [{ ...sample, minVelocity: 1 }],
    ])
      assert.throws(() => inspect({ samples }), /strings velocity layer/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('packaged sample banks preserve the source recordings, settings, credits and take order', () => {
  const root = temporaryRoot();
  try {
    writePayload(root, path.join(root, 'ossia'));
    const audio = path.join(root, 'ui/audio');
    const licenses = path.join(root, 'licenses');
    fs.rmSync(audio, { recursive: true });
    fs.cpSync(path.resolve('resources/audio'), audio, { recursive: true });
    const manifest = path.join(audio, 'manifest.json');
    const catalog = JSON.parse(fs.readFileSync(manifest, 'utf8'));
    const credits = [];
    for (const bank of Object.values(catalog.instruments)) {
      for (const source of bank.sources ?? []) {
        credits.push(source.author, source.licenseUrl);
        const notice = path.join(licenses, source.notice);
        fs.mkdirSync(path.dirname(notice), { recursive: true });
        fs.copyFileSync(path.join(audio, source.notice), notice);
      }
    }
    fs.writeFileSync(path.join(licenses, 'THIRD-PARTY-NOTICES.md'), credits.join('\n'));
    assert.throws(() => verifyAudioBanks(root), /unexpected bundled sound/);
    for (const name of Object.keys(catalog.instruments))
      if (name !== 'piano') fs.rmSync(path.join(audio, name), { recursive: true });
    inspectPayload(root);
    verifyAudioBanks(root);
    catalog.instruments.piano.samples.reverse();
    fs.writeFileSync(manifest, JSON.stringify(catalog));
    assert.throws(() => verifyAudioBanks(root), /take order/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test('packaged piano blends require aligned velocity centers and correlations', () => {
  const root = temporaryRoot();
  try {
    writePayload(root, path.join(root, 'ossia'));
    const samples = [1, 64, 96].map((minVelocity, i) => ({
      pitch: 60,
      minVelocity,
      maxVelocity: [63, 95, 127][i],
      correlationToNext: i < 2 ? 0.35 : undefined,
      ogg: 'test.ogg',
      mp3: 'test.mp3',
    }));
    const inspect = (pianoVelocities, layers = samples) => {
      fs.writeFileSync(
        path.join(root, 'ui/audio/manifest.json'),
        JSON.stringify({ instruments: { piano: { pianoVelocities, samples: layers } } }),
      );
      inspectPayload(root);
    };
    inspect([48, 80, 112], [samples[1], samples[0], samples[2]]);
    for (const centers of [null, [], [48, 80], [48, 63, 112], [48, 80, 128]]) {
      assert.throws(() => inspect(centers), /piano blend/);
    }
    for (const correlationToNext of [undefined, null, 1.1, -0.1]) {
      assert.throws(
        () => inspect([48, 80, 112], [{ ...samples[0], correlationToNext }, ...samples.slice(1)]),
        /piano blend/,
      );
    }
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
