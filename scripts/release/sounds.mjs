import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { soundReleases } from '../audio/packs.mjs';
import { cosClient, fileDigest, objectKey, putObject } from './cos.mjs';
import { OSSIA_SOURCE } from './download-source.mjs';
import { checkAvailability } from './mirror-verification.mjs';
import { objectExists } from './mirrors.mjs';
import { parseTag } from './version.mjs';

/** Publish only new immutable objects. Verify reused releases before exposing a client. */
export async function publishSounds(tag, dir, env = process.env) {
  parseTag(tag);
  const current = new Map(soundReleases().map((r) => [r.id, r]));
  for (const entry of current.values()) {
    const relative = `dependencies/sounds/${entry.id}/${entry.revision}/${entry.file}`;
    if (dir && entry.tag === tag) {
      const file = join(dir, entry.file);
      const digest = await fileDigest(file);
      if (digest.size !== entry.size || digest.sha256 !== entry.sha256)
        throw new Error('Bad staged sound ' + file);
      const client = cosClient({
        secretId: env.OSSIA_RELEASES_SECRET_ID,
        secretKey: env.OSSIA_RELEASES_SECRET_KEY,
        securityToken: env.OSSIA_RELEASES_SECURITY_TOKEN,
      });
      const key = objectKey(env.OSSIA_RELEASES_PREFIX, relative);
      const bucket = env.OSSIA_RELEASES_BUCKET;
      const region = env.OSSIA_RELEASES_REGION;
      if (!(await objectExists(client, bucket, region, key))) {
        await putObject({
          client,
          key,
          bucket,
          region,
          file,
          acl: env.OSSIA_RELEASES_ACL,
          contentType: 'application/zip',
          cacheControl: 'public, max-age=31536000, immutable',
        });
      }
    } else {
      await checkAvailability(
        `https://github.com/micooz/ossia/releases/download/${entry.tag}/${entry.file}`,
        entry.size,
      );
    }
    await checkAvailability(`${OSSIA_SOURCE}/${relative}`, entry.size);
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  await publishSounds(process.argv[2], process.argv[3]);
