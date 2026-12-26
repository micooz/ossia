import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

import { cosClient, objectKey, putObject } from '../release/cos.mjs';
import { OSSIA_SOURCE } from '../release/download-source.mjs';
import { compile, signed, digest } from './manifest.mjs';

const root = 'website/dist/community';
const env = process.env;
const config = JSON.parse(readFileSync('community/community.json'));
const payload = compile(config);
const files = [...new Set(config.channels.flatMap((ch) => (ch.image ? [ch.image] : [])))];
const name = 'community.json';
const official = 'https://ossia.apporz.com';

function checkRevision() {
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim();
  if (!env.GITHUB_ACTIONS) return;
  git('fetch', '--no-tags', 'origin', 'main');
  for (const path of ['community', 'scripts/community', '.github/workflows/pages.yml']) {
    if (git('rev-parse', 'FETCH_HEAD:' + path) !== git('rev-parse', 'HEAD:' + path))
      throw new Error('Superseded publication');
  }
  const previous = git('log', '-2', '--format=%H', '--', 'community/community.json').split('\n')[1];
  if (
    previous &&
    config.revision <= JSON.parse(git('show', previous + ':community/community.json')).revision
  )
    throw new Error('Increase the community revision');
}

async function check(origin, path, sha) {
  for (let attempt = 0; attempt < 8; attempt++) {
    try {
      const response = await fetch(origin + '/community/' + path, {
        signal: AbortSignal.timeout(15000),
      });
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
    checkRevision();
    const envelope = signed(
      payload,
      env.OSSIA_COMMUNITY_SIGNING_KEY,
      readFileSync('community/public.pem'),
    );
    mkdirSync(join(root, 'images'), { recursive: true });
    for (const path of files)
      writeFileSync(join(root, path), readFileSync(join('community', path)));
    writeFileSync(join(root, name), envelope);
    break;
  }
  case 'mirror':
    checkRevision();
    await mirror();
    break;
  case 'stage': {
    checkRevision();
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
