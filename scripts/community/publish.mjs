import { execFileSync } from 'node:child_process';
import { verify } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

import { cosClient, objectKey, putObject } from '../release/cos.mjs';
import { OSSIA_SOURCE } from '../release/download-source.mjs';
import { compile, signed, digest, png } from './manifest.mjs';

const root = 'website/dist/community';
const env = process.env;
const config = JSON.parse(readFileSync('community/community.json'));
const payload = compile(config);
const files = [...new Set(config.channels.flatMap((ch) => (ch.image ? [ch.image] : [])))];
const name = 'community.json';
const official = 'https://ossia.apporz.com';

const publicKey = readFileSync('community/public.pem');

function git(...args) {
  return execFileSync('git', args, { encoding: 'utf8' }).trim();
}

function checkHead() {
  if (!env.GITHUB_ACTIONS) return;
  git('fetch', '--no-tags', 'origin', 'main');
  for (const path of ['community', 'scripts/community', '.github/workflows/pages.yml']) {
    if (git('rev-parse', 'FETCH_HEAD:' + path) !== git('rev-parse', 'HEAD:' + path))
      throw new Error('Superseded publication');
  }
}

// Include images needed by cached directories until expiry or explicit removal.
function retainedImages() {
  const paths = new Set(files);
  if (!env.GITHUB_ACTIONS && !existsSync('.git')) return paths;
  const path = 'community/community.json';
  // Draft revisions before the publisher existed were never release candidates.
  const [beforePublisher] = git(
    'log',
    '--first-parent',
    '--reverse',
    '--diff-filter=A',
    '--format=%P',
    '--',
    'scripts/community/publish.mjs',
  ).split(/\s/);
  const commits = git(
    'log',
    '--first-parent',
    '--diff-filter=AM',
    '--format=%H',
    beforePublisher ? beforePublisher + '..HEAD' : 'HEAD',
    '--',
    path,
  ).split('\n');
  for (const commit of commits.filter(Boolean)) {
    const bytes = git('show', commit + ':' + path);
    let previous;
    try {
      previous = JSON.parse(bytes);
    } catch {
      // A malformed intermediate commit could never have been published.
      continue;
    }
    if (!Number.isSafeInteger(previous?.revision)) continue;
    if (
      previous.revision > config.revision ||
      (previous.revision === config.revision && JSON.stringify(previous) !== JSON.stringify(config))
    ) {
      throw new Error('Increase the community revision beyond ' + previous.revision);
    }
    if (!Array.isArray(previous.channels)) continue;
    for (const channel of previous.channels) {
      if (
        channel?.type !== 'qrcode' ||
        typeof channel.image !== 'string' ||
        !/^images\/[a-f0-9]{64}\.png$/.test(channel.image)
      )
        continue;
      if (channel.expiresAt !== undefined && !(Date.parse(channel.expiresAt) > Date.now()))
        continue;
      if (existsSync(join('community', channel.image))) paths.add(channel.image);
    }
  }
  return paths;
}

async function fetchCommunity(origin, path) {
  const url = origin + '/community/' + path;
  const response = await fetch(url, {
    headers: {
      'User-Agent': 'ossia-community/1.0 (+https://github.com/micooz/ossia)',
      Accept: path === name ? 'application/json' : 'image/png',
    },
    cache: 'no-store',
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok && response.status !== 404) {
    const details = ['server', 'cf-ray', 'cf-mitigated', 'x-github-request-id', 'x-cos-request-id']
      .filter((key) => response.headers.has(key))
      .map((key) => key + '=' + response.headers.get(key));
    const message = [url, 'HTTP ' + response.status, ...details].join(' ');
    if (
      origin === official &&
      response.status === 403 &&
      response.headers.get('cf-mitigated') === 'challenge' &&
      env.PAGES_SHA
    ) {
      // The build checks every revision on this first-parent chain. Only a
      // successful deployment from that chain can stand in for a CDN read.
      const deployed = env.PAGES_SHA;
      if (
        !/^[a-f0-9]{40}$/.test(deployed) ||
        !git('rev-list', '--first-parent', 'HEAD').split('\n').includes(deployed) ||
        (process.argv[2] !== 'build' && deployed !== git('rev-parse', 'HEAD'))
      )
        throw new Error('Unexpected Pages deployment: ' + deployed);
      console.warn(message, 'Using Pages deployment', deployed);
      return null;
    }
    throw new Error(message);
  }
  return response;
}

async function checkPublished(origin) {
  const response = await fetchCommunity(origin, name);
  if (!response || response.status === 404) return;
  const envelope = await response.json();
  const bytes = Buffer.from(envelope.payload, 'base64');
  if (!verify(null, bytes, publicKey, Buffer.from(envelope.signature, 'base64')))
    throw new Error('Invalid community signature at ' + origin);
  const { revision } = JSON.parse(bytes.toString('utf8'));
  if (
    !Number.isSafeInteger(revision) ||
    revision < 1 ||
    revision > config.revision ||
    (revision === config.revision && !bytes.equals(Buffer.from(payload)))
  )
    throw new Error('Conflicting community revision ' + revision + ' at ' + origin);
}

async function checkPublication() {
  checkHead();
  await Promise.all([official, OSSIA_SOURCE].map(checkPublished));
}

async function check(origin, path, sha) {
  for (let attempt = 0; attempt < 8; attempt++) {
    try {
      const response = await fetchCommunity(origin, path);
      if (!response) break;
      const bytes = Buffer.from(await response.arrayBuffer());
      if (!response.ok || digest(bytes) !== sha)
        throw new Error('Unexpected content for ' + path + ' on ' + origin);
      console.log('Verified', origin, path);
      return bytes;
    } catch (error) {
      if (attempt === 7) throw error;
      await delay(5000);
    }
  }
  const bytes = readFileSync(join(root, path));
  if (digest(bytes) !== sha) throw new Error('Unexpected Pages artifact: ' + path);
  console.log('Verified Pages artifact', path);
  return bytes;
}

async function mirror() {
  for (const key of ['BUCKET', 'REGION', 'SECRET_ID', 'SECRET_KEY'])
    if (!env['OSSIA_RELEASES_' + key]) throw new Error('Missing COS configuration: ' + key);
  const client = cosClient({
    secretId: env.OSSIA_RELEASES_SECRET_ID,
    secretKey: env.OSSIA_RELEASES_SECRET_KEY,
    securityToken: env.OSSIA_RELEASES_SECURITY_TOKEN,
  });
  for (const path of [...files, name]) {
    if (path === name) await checkPublication();
    const body = readFileSync(join(root, path));
    await putObject({
      client,
      bucket: env.OSSIA_RELEASES_BUCKET,
      region: env.OSSIA_RELEASES_REGION,
      acl: env.OSSIA_RELEASES_ACL,
      key: objectKey(env.OSSIA_RELEASES_PREFIX, 'community', path),
      body,
      contentType: path === name ? 'application/json' : 'image/png',
      cacheControl: path === name ? 'no-cache' : 'public,max-age=31536000,immutable',
    });
    await check(OSSIA_SOURCE, path, digest(body));
  }
}

switch (process.argv[2]) {
  case 'build': {
    const paths = retainedImages();
    if (env.GITHUB_ACTIONS) await checkPublication();
    const envelope = signed(payload, env.OSSIA_COMMUNITY_SIGNING_KEY, publicKey);
    mkdirSync(join(root, 'images'), { recursive: true });
    for (const path of paths) {
      const bytes = readFileSync(join('community', path));
      if (png(bytes) !== path) throw new Error('Invalid image: ' + path);
      writeFileSync(join(root, path), bytes);
    }
    writeFileSync(join(root, name), envelope);
    break;
  }
  case 'mirror':
    await mirror();
    break;
  case 'stage': {
    checkHead();
    mkdirSync(join(root, 'images'), { recursive: true });
    for (const path of files) {
      const bytes = await check(official, path, digest(readFileSync(join('community', path))));
      writeFileSync(join(root, path), bytes);
    }
    const envelope = await check(official, name, env.COMMUNITY_SHA);
    writeFileSync(join(root, name), envelope);
    break;
  }
  default:
    throw new Error('Expected build, stage or mirror');
}
