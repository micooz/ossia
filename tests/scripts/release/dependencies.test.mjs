import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, mkdir, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { test } from 'vite-plus/test';

import { verifyDependencies } from '../../../scripts/release/mirror-verification.mjs';
import { publishDependencies } from '../../../scripts/release/mirrors.mjs';

test('mirror verification checks availability without downloading files; full mode checks bytes', async () => {
  const bytes = Buffer.from('model');
  const digest = (value) => createHash('sha256').update(value).digest('hex');
  const entry = { group: 'test', path: 'test/v1/file', size: bytes.length, sha256: digest(bytes) };
  let corrupt = false;
  let missing = false;
  let length = bytes.length;
  const methods = [];
  const server = createServer((request, response) => {
    if (request.url !== '/dependencies/test/v1/file') {
      response.writeHead(404).end();
    } else {
      methods.push(request.method);
      if (methods.length === 1) return response.writeHead(503).end();
      if (missing) {
        response.writeHead(404).end();
        return;
      }
      response.setHeader('Content-Length', length);
      response.end(corrupt ? Buffer.from('wrong') : bytes);
    }
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const options = { entries: [entry], baseUrl: `http://127.0.0.1:${server.address().port}` };
    await verifyDependencies(options);
    assert.deepEqual(methods, ['HEAD', 'HEAD']);
    corrupt = true;
    await verifyDependencies(options);
    await assert.rejects(verifyDependencies({ ...options, full: true }), /SHA-256 mismatch/);
    length = 4;
    await assert.rejects(verifyDependencies(options), /Content-Length/);
    missing = true;
    await assert.rejects(verifyDependencies(options), /HTTP 404/);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test('requires redistribution review and verifies all upstream content before upload', async () => {
  const bytes = Buffer.from('test');
  const server = createServer((request, response) => {
    if (request.url.startsWith('/dependencies/')) return response.writeHead(404).end();
    response.end(bytes);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const url = `http://127.0.0.1:${server.address().port}/file`;
    const entry = {
      group: 'test',
      path: 'test/v1/file',
      url,
      size: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    };
    const options = {
      entries: [entry],
      reviews: {},
      dryRun: true,
      baseUrl: `http://127.0.0.1:${server.address().port}`,
    };
    await assert.rejects(publishDependencies(options), /redistribution review/);
    options.reviews.test = {
      redistribution: true,
      evidence: 'review record',
      notice: 'test notice',
    };
    await publishDependencies(options);
    await assert.rejects(
      publishDependencies({ ...options, entries: [{ ...entry, sha256: '0'.repeat(64) }] }),
      /SHA-256 mismatch/,
    );
    await assert.rejects(
      publishDependencies({ ...options, entries: [{ ...entry, path: '../file' }] }),
      /invalid path/,
    );
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test('existing mirror objects use HEAD only and are never overwritten', async () => {
  const bytes = Buffer.from('test');
  const requests = [];
  const server = createServer((request, response) => {
    requests.push(`${request.method} ${request.url}`);
    response.setHeader('Content-Length', bytes.length);
    response.end(bytes);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const baseUrl = `http://127.0.0.1:${server.address().port}`;
    const entry = {
      group: 'test',
      path: 'test/v1/file',
      url: `${baseUrl}/file`,
      size: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    };
    const uploads = [];
    const client = {
      headObject: async () => ({}),
      putObject: async ({ Key }) => {
        uploads.push(Key);
      },
      uploadFile: async ({ Key }) => {
        uploads.push(Key);
      },
    };
    await publishDependencies({
      entries: [entry],
      reviews: {
        test: { redistribution: true, evidence: 'review record', notice: 'test notice' },
      },
      client,
      baseUrl,
      bucket: 'bucket',
      region: 'region',
    });
    assert.equal(uploads.length, 2);
    assert.ok(uploads.every((key) => key.startsWith('dependencies/notices/')));
    assert.deepEqual(requests, ['HEAD /dependencies/test/v1/file']);
    requests.length = 0;
    await publishDependencies({
      entries: [entry],
      reviews: { test: { redistribution: true, evidence: 'review record', notice: 'test notice' } },
      baseUrl,
      dryRun: true,
    });
    assert.deepEqual(requests, ['HEAD /dependencies/test/v1/file']);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test('a stored object that is not publicly accessible stops publication', async () => {
  const server = createServer((_request, response) => response.writeHead(404).end());
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const options = {
      entries: [
        {
          group: 'test',
          path: 'test/v1/file',
          url: 'http://invalid',
          size: 4,
          sha256: '0'.repeat(64),
        },
      ],
      reviews: { test: { redistribution: true, evidence: 'review record', notice: 'test notice' } },
      baseUrl: `http://127.0.0.1:${server.address().port}`,
      client: {
        headObject: async () => ({}),
        putObject: async () => {
          throw new Error('unexpected upload');
        },
      },
      bucket: 'bucket',
      region: 'region',
    };
    await assert.rejects(publishDependencies(options), /not publicly accessible/);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test('existing objects with a wrong public length fail before upload', async () => {
  const server = createServer((_request, response) => {
    response.setHeader('Content-Length', 3);
    response.end('bad');
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const client = {
      headObject: async () => ({}),
      putObject: async () => {
        throw new Error('unexpected upload');
      },
    };
    const options = {
      entries: [
        {
          group: 'test',
          path: 'test/v1/file',
          url: 'http://invalid',
          size: 4,
          sha256: '0'.repeat(64),
        },
      ],
      reviews: { test: { redistribution: true, evidence: 'review record', notice: 'test notice' } },
      baseUrl: `http://127.0.0.1:${server.address().port}`,
      client,
      bucket: 'bucket',
      region: 'region',
    };
    await assert.rejects(publishDependencies(options), /Content-Length/);
    await assert.rejects(publishDependencies({ ...options, dryRun: true }), /Content-Length/);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test('new objects are downloaded, uploaded and fully verified', async () => {
  const bytes = Buffer.from('test');
  const requests = [];
  let corruptMirror = false;
  const server = createServer((request, response) => {
    requests.push(`${request.method} ${request.url}`);
    response.setHeader('Content-Length', bytes.length);
    response.end(request.url.startsWith('/accelerated/') && corruptMirror ? 'fail' : bytes);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const baseUrl = `http://127.0.0.1:${server.address().port}`;
    const entry = {
      group: 'test',
      path: 'test/v1/file',
      url: `${baseUrl}/file`,
      size: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    };
    const uploads = [];
    const client = {
      getObjectUrl({ Key, Sign }) {
        assert.equal(Sign, false);
        return baseUrl + '/accelerated/' + Key;
      },
      headObject: async () => {
        throw Object.assign(new Error('missing'), { statusCode: 404, code: '404' });
      },
      uploadFile: async ({ Key }) => uploads.push(Key),
      putObject: async ({ Key }) => uploads.push(Key),
    };
    const options = {
      entries: [entry],
      reviews: { test: { redistribution: true, evidence: 'review record', notice: 'test notice' } },
      baseUrl,
      client,
      bucket: 'bucket',
      region: 'region',
    };
    await publishDependencies(options);
    assert.ok(uploads.includes('dependencies/test/v1/file'));
    assert.deepEqual(requests, [
      'GET /file',
      'GET /accelerated/dependencies/test/v1/file',
      'HEAD /dependencies/test/v1/file',
    ]);
    corruptMirror = true;
    await assert.rejects(publishDependencies(options), /SHA-256 mismatch/);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test('staging reuses only files with the expected size and hash', async () => {
  const bytes = Buffer.from('test');
  let requests = 0;
  const server = createServer((request, response) => {
    if (request.url.startsWith('/dependencies/')) return response.writeHead(404).end();
    requests += 1;
    response.end(bytes);
  });
  const stageDir = await mkdtemp(join(tmpdir(), 'ossia-dependency-test-'));
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const entry = {
      group: 'test',
      path: 'test/v1/file',
      url: `http://127.0.0.1:${server.address().port}/file`,
      size: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    };
    const options = {
      entries: [entry],
      reviews: { test: { redistribution: true, evidence: 'review record', notice: 'test notice' } },
      stageDir,
      dryRun: true,
      baseUrl: `http://127.0.0.1:${server.address().port}`,
    };
    const file = join(stageDir, entry.path);
    await mkdir(dirname(file), { recursive: true });
    await writeFile(file, bytes);
    await publishDependencies(options);
    assert.equal(requests, 0);
    await writeFile(file, 'fail');
    await publishDependencies(options);
    assert.equal(requests, 1);
  } finally {
    await new Promise((resolve) => server.close(resolve));
    await rm(stageDir, { recursive: true, force: true });
  }
});

test('publishes a missing object when COS reports code 404', async () => {
  const bytes = Buffer.from('test');
  const server = createServer((request, response) =>
    response.writeHead(200, { 'Content-Length': bytes.length }).end(bytes),
  );
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const baseUrl = `http://127.0.0.1:${server.address().port}`;
    const entry = {
      group: 'test',
      path: 'test/v1/file',
      url: `${baseUrl}/file`,
      size: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    };
    const keys = [];
    const client = {
      getObjectUrl({ Key, Sign }) {
        assert.equal(Sign, false);
        return baseUrl + '/accelerated/' + Key;
      },
      headObject: async () => {
        throw Object.assign(new Error('Not Found'), { statusCode: 404, code: '404' });
      },
      uploadFile: async ({ Key }) => {
        keys.push(Key);
      },
      putObject: async ({ Key }) => {
        keys.push(Key);
      },
    };
    await publishDependencies({
      entries: [entry],
      reviews: { test: { redistribution: true, evidence: 'review record', notice: 'test notice' } },
      baseUrl,
      client,
      bucket: 'bucket',
      region: 'region',
    });
    assert.ok(keys.includes('dependencies/test/v1/file'));
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});
