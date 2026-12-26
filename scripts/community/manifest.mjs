import { createHash, sign, verify, createPublicKey } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { PNG } from 'pngjs';

export function digest(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

export function png(bytes) {
  if (
    bytes.length < 33 ||
    bytes.length > 1024 * 1024 ||
    bytes.subarray(0, 8).toString('hex') !== '89504e470d0a1a0a' ||
    [16, 20].some((offset) => bytes.readUInt32BE(offset) < 1 || bytes.readUInt32BE(offset) > 2048)
  ) {
    throw new Error('Expected a PNG up to 1 MiB and 2048 × 2048');
  }
  PNG.sync.read(bytes);
  return 'images/' + digest(bytes) + '.png';
}

export function timestamp(value) {
  if (
    typeof value !== 'string' ||
    !/^\d{4}-\d\d-\d\dT\d\d:\d\d(:\d\d(\.\d+)?)?(Z|[+-]\d\d:\d\d)$/.test(value) ||
    !Number.isFinite(Date.parse(value)) ||
    Date.parse(value) < 0 ||
    new Date(value.slice(0, 10) + 'T00:00:00Z').toISOString().slice(0, 10) !== value.slice(0, 10)
  ) {
    throw new Error('Expected ISO date with time zone: ' + value);
  }
  return Date.parse(value);
}

function text(value) {
  return typeof value === 'string' && value.trim() && value.length <= 512;
}

/** Keep the URL intact except for the slash on a bare origin. */
export function addressLabel(url) {
  const parsed = new URL(url);
  return parsed.href === parsed.origin + '/' ? parsed.origin : url;
}

export function compile(manifest, root = 'community', pending = new Map()) {
  const { schemaVersion, revision, channels } = structuredClone(manifest);
  if (
    schemaVersion !== 1 ||
    !Number.isSafeInteger(revision) ||
    revision < 1 ||
    !Array.isArray(channels) ||
    channels.length > 64
  )
    throw new Error('Invalid community manifest');
  const ids = new Set();
  for (const ch of channels) {
    if (typeof ch.id !== 'string' || !/^[a-z][a-z0-9-]{0,63}$/.test(ch.id) || ids.has(ch.id))
      throw new Error('Invalid or duplicate ID: ' + ch.id);
    ids.add(ch.id);
    const fields = [
      'id',
      'type',
      'title',
      'description',
      'startsAt',
      'expiresAt',
      ...(ch.type === 'link' ? ['url', 'label'] : ['image', 'name', 'hint']),
    ];
    if (Object.keys(ch).some((key) => !fields.includes(key)))
      throw new Error('Unknown field in ' + ch.id);
    for (const key of ['title', 'description', 'name', 'hint']) {
      if (key !== 'title' && ch[key] === undefined) continue;
      for (const locale of ['zh-CN', 'en-US'])
        if (!text(ch[key]?.[locale])) throw new Error(ch.id + ': missing ' + key + ' ' + locale);
    }
    for (const key of ['startsAt', 'expiresAt']) if (key in ch) ch[key] = timestamp(ch[key]);
    if (ch.startsAt >= ch.expiresAt) throw new Error('Invalid time range: ' + ch.id);
    if (ch.type === 'link') {
      if (!text(ch.url)) throw new Error('Invalid HTTPS link: ' + ch.id);
      const url = new URL(ch.url);
      if (ch.label === undefined) ch.label = addressLabel(ch.url);
      if (!text(ch.label) || url.protocol !== 'https:' || url.username || url.password)
        throw new Error('Invalid HTTPS link: ' + ch.id);
    } else if (ch.type === 'qrcode') {
      if (
        typeof ch.image !== 'string' ||
        !/^images\/[0-9a-f]{64}\.png$/.test(ch.image) ||
        png(pending.get(ch.image) ?? readFileSync(join(root, ch.image))) !== ch.image
      )
        throw new Error('Invalid image: ' + ch.id);
    } else throw new Error('Unknown channel type: ' + ch.type);
  }
  const payload = JSON.stringify({ schemaVersion, revision, channels });
  if (Buffer.byteLength(payload) > 96 * 1024) throw new Error('Manifest too large');
  return payload;
}

export function signed(payload, privateKey, publicKey) {
  const bytes = Buffer.from(payload);
  const signature = sign(null, bytes, privateKey);
  if (!verify(null, bytes, createPublicKey(publicKey), signature))
    throw new Error('Community key mismatch');
  return JSON.stringify({
    payload: bytes.toString('base64'),
    signature: signature.toString('base64'),
  });
}
