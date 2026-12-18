import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createWriteStream } from 'node:fs';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { pathToFileURL } from 'node:url';

import { cosClient, fileDigest, objectKey, putObject } from './cos.mjs';
import { OSSIA_SOURCE } from './download-source.mjs';
import { checkAvailability, verifyDependencies } from './mirror-verification.mjs';
import { publishUpdateFeedFromArgs } from './publish-update-feed.mjs';

async function fetchFile(url, file, expected) {
  const response = await fetch(url, { signal: AbortSignal.timeout(1_800_000) });
  if (!response.ok || !response.body) throw new Error(`${url}: HTTP ${response.status}`);
  const hash = createHash('sha256');
  let size = 0;
  await pipeline(
    Readable.fromWeb(response.body),
    async function* (stream) {
      for await (const chunk of stream) {
        size += chunk.length;
        if (size > expected.size) throw new Error(`${url}: size exceeds expected`);
        hash.update(chunk);
        yield chunk;
      }
    },
    createWriteStream(file),
  );
  if (size !== expected.size || hash.digest('hex') !== expected.sha256) {
    throw new Error(`${url}: size or SHA-256 mismatch`);
  }
}

async function publicObjectExists(url, expectedSize) {
  const response = await fetch(url, { method: 'HEAD', signal: AbortSignal.timeout(30_000) });
  if (response.status === 404) return false;
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  if (response.headers.get('content-length') !== String(expectedSize))
    throw new Error(`${url}: missing or incorrect Content-Length`);
  return true;
}

export async function objectExists(client, bucket, region, key) {
  try {
    await client.headObject({ Bucket: bucket, Region: region, Key: key });
    return true;
  } catch (error) {
    const code = error.code ?? error.error?.Code;
    if (
      error.statusCode === 404 &&
      (!code || code === 'NoSuchKey' || code === 'NotFound' || code === '404')
    )
      return false;
    throw error;
  }
}

/** Publish missing reviewed dependencies and verify their public bytes. */
export async function publishDependencies({
  entries,
  reviews,
  baseUrl,
  prefix,
  client,
  bucket,
  region,
  acl,
  stageDir,
  dryRun = false,
}) {
  const groups = [...new Set(entries.map((entry) => entry.group))];
  for (const group of groups) {
    const review = reviews[group];
    if (
      !review ||
      typeof review.notice !== 'string' ||
      !review.notice.trim() ||
      typeof review.evidence !== 'string' ||
      !review.evidence.trim() ||
      review.redistribution !== true
    ) {
      throw new Error(`redistribution review and notice required for ${group}`);
    }
  }
  const directory = stageDir
    ? resolve(stageDir)
    : await mkdtemp(join(tmpdir(), 'ossia-dependencies-'));
  await mkdir(directory, { recursive: true });
  try {
    for (const entry of entries) {
      if (!/^[a-zA-Z0-9._/-]+$/.test(entry.path) || entry.path.split('/').includes('..'))
        throw new Error(`invalid path ${entry.path}`);
    }
    const missing = [];
    let next = 0;
    const workers = Array.from({ length: Math.min(4, entries.length) }, async () => {
      while (next < entries.length) {
        const entry = entries[next++];
        const url = `${baseUrl.replace(/\/$/, '')}/dependencies/${entry.path}`;
        const exists = dryRun
          ? await publicObjectExists(url, entry.size)
          : await objectExists(
              client,
              bucket,
              region,
              objectKey(prefix, 'dependencies', entry.path),
            );
        if (exists) {
          if (!dryRun && !(await publicObjectExists(url, entry.size)))
            throw new Error(`${url}: existing object is not publicly accessible`);
          console.log(`Existing mirror ${entry.path}`);
          continue;
        }
        missing.push(entry);
        const file = join(directory, entry.path);
        await mkdir(dirname(file), { recursive: true });
        let cached;
        try {
          cached = await fileDigest(file);
        } catch (error) {
          if (error.code !== 'ENOENT') throw error;
        }
        if (cached?.size === entry.size && cached.sha256 === entry.sha256) {
          console.log(`Verified cached ${entry.path}`);
        } else {
          console.log(`Checking upstream ${entry.path}`);
          await fetchFile(entry.url, file, entry);
        }
      }
    });
    const results = await Promise.allSettled(workers);
    const failed = results.find((result) => result.status === 'rejected');
    if (failed) throw failed.reason;
    if (dryRun) return;
    const noticeIndex = {};
    for (const group of groups) {
      const notice = reviews[group].notice;
      const file = join(directory, 'notice.txt');
      await writeFile(file, notice);
      const digest = await fileDigest(file);
      noticeIndex[group] = `${group}/${digest.sha256}.txt`;
      await putObject({
        client,
        bucket,
        region,
        key: objectKey(prefix, 'dependencies', 'notices', group, `${digest.sha256}.txt`),
        file,
        acl,
        contentType: 'text/plain; charset=utf-8',
        cacheControl: 'public, max-age=31536000, immutable',
      });
    }
    await putObject({
      client,
      bucket,
      region,
      acl,
      key: objectKey(prefix, 'dependencies', 'notices', 'index.json'),
      body: Buffer.from(JSON.stringify(noticeIndex, null, 2)),
      contentType: 'application/json',
      cacheControl: 'public, max-age=60',
    });
    next = 0;
    const mirrorWorkers = Array.from({ length: Math.min(4, missing.length) }, async () => {
      while (next < missing.length) {
        const entry = missing[next++];
        const url = `${baseUrl.replace(/\/$/, '')}/dependencies/${entry.path}`;
        const file = join(directory, entry.path);
        const key = objectKey(prefix, 'dependencies', entry.path);
        if (await objectExists(client, bucket, region, key))
          throw new Error(`${entry.path}: object appeared during publication`);
        console.log(`Uploading mirror ${entry.path}`);
        await putObject({
          client,
          bucket,
          region,
          key,
          file,
          acl,
          contentType: 'application/octet-stream',
          cacheControl: 'public, max-age=31536000, immutable',
        });
        console.log(`Checking mirror ${entry.path}`);
        const verified = join(directory, '.verified', entry.path);
        await mkdir(dirname(verified), { recursive: true });
        try {
          const origin = client.getObjectUrl({
            Bucket: bucket,
            Region: region,
            Key: key,
            Sign: false,
          });
          await fetchFile(origin, verified, entry);
          await checkAvailability(url, entry.size);
        } finally {
          await rm(verified, { force: true });
        }
      }
    });
    const mirrorResults = await Promise.allSettled(mirrorWorkers);
    const mirrorFailure = mirrorResults.find((result) => result.status === 'rejected');
    if (mirrorFailure) throw mirrorFailure.reason;
  } finally {
    if (!stageDir) await rm(directory, { recursive: true, force: true });
  }
}

async function publishDependenciesFromArgs(args) {
  const reviewPath = args.find((arg) => arg.startsWith('--reviews='))?.slice('--reviews='.length);
  if (!reviewPath) throw new Error('provide --reviews=<review.json>');
  const stageDir = args.find((arg) => arg.startsWith('--stage-dir='))?.slice('--stage-dir='.length);
  const reviews = JSON.parse(await readFile(resolve(reviewPath), 'utf8'));
  const entries = JSON.parse(
    execFileSync(
      'cargo',
      ['run', '--quiet', '-p', 'ossia-backend', '--bin', 'dependency-manifest'],
      { encoding: 'utf8' },
    ),
  );
  const env = process.env;
  const dryRun = args.includes('--dry-run');
  if (
    !dryRun &&
    [
      'OSSIA_RELEASES_URL',
      'OSSIA_RELEASES_BUCKET',
      'OSSIA_RELEASES_REGION',
      'OSSIA_RELEASES_SECRET_ID',
      'OSSIA_RELEASES_SECRET_KEY',
    ].some((key) => !env[key])
  )
    throw new Error('Ossia release storage configuration is required');
  await publishDependencies({
    entries,
    reviews,
    stageDir,
    dryRun,
    baseUrl: env.OSSIA_RELEASES_URL || OSSIA_SOURCE,
    prefix: env.OSSIA_RELEASES_PREFIX,
    bucket: env.OSSIA_RELEASES_BUCKET,
    region: env.OSSIA_RELEASES_REGION,
    acl: env.OSSIA_RELEASES_ACL,
    client: dryRun
      ? undefined
      : cosClient({
          secretId: env.OSSIA_RELEASES_SECRET_ID,
          secretKey: env.OSSIA_RELEASES_SECRET_KEY,
          securityToken: env.OSSIA_RELEASES_SECURITY_TOKEN,
        }),
  });
}

async function main([command, ...args]) {
  if (command === 'publish-dependencies') return publishDependenciesFromArgs(args);
  if (
    command === 'verify-dependencies' &&
    (args.length === 0 || (args.length === 1 && args[0] === '--full'))
  )
    return verifyDependencies({ full: args.length === 1 });
  if (command === 'publish-updates') return publishUpdateFeedFromArgs(args);
  throw new Error('usage: mirrors.mjs <publish-dependencies|verify-dependencies|publish-updates>');
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
