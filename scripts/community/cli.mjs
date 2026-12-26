import { readFileSync, writeFileSync } from 'node:fs';
import { parseArgs } from 'node:util';

import { addressLabel, compile, png, timestamp } from './manifest.mjs';

const {
  positionals: [action, id, ...extra],
  values,
} = parseArgs({
  allowPositionals: true,
  options: {
    image: { type: 'string' },
    url: { type: 'string' },
    'expires-at': { type: 'string' },
    'expires-in': { type: 'string' },
  },
});
const file = 'community/community.json';
const config = JSON.parse(readFileSync(file, 'utf8'));
const pending = new Map();
const now = Date.now();
if (action === 'update' && !extra.length && Object.keys(values).length) {
  const channel = config.channels.find((ch) => ch.id === id);
  if (!channel) throw new Error('Unknown channel: ' + id);
  if (values.image !== undefined) {
    const bytes = readFileSync(values.image);
    channel.image = png(bytes);
    pending.set(channel.image, bytes);
  }
  if (values.url !== undefined) {
    if (channel.type !== 'link') throw new Error('Expected a link channel: ' + id);
    if (channel.label === channel.url || channel.label === addressLabel(channel.url))
      delete channel.label;
    channel.url = values.url;
  }
  if (values['expires-at'] !== undefined) channel.expiresAt = values['expires-at'];
  if (values['expires-in'] !== undefined) {
    const match = /^([1-9]\d*)([dh])$/.exec(values['expires-in']);
    if (!match || values['expires-at'] !== undefined)
      throw new Error('Use either --expires-in 7d/24h or --expires-at');
    channel.expiresAt = new Date(
      now + Number(match[1]) * (match[2] === 'd' ? 24 : 1) * 3600000,
    ).toISOString();
  }
  config.revision++;
} else if (!['list', 'validate'].includes(action) || id || Object.keys(values).length) {
  throw new Error(
    'pnpm community list | validate | update ID [--image PNG | --url HTTPS] [--expires-at ISO | --expires-in 7d]',
  );
}
compile(config, 'community', pending);
if (action === 'update') {
  for (const [path, bytes] of pending) writeFileSync('community/' + path, bytes);
  writeFileSync(file, JSON.stringify(config, null, 2) + '\n');
}
for (const ch of config.channels) {
  const left = ch.expiresAt ? timestamp(ch.expiresAt) - now : Infinity;
  const state =
    left <= 0 ? 'expired' : ch.startsAt && timestamp(ch.startsAt) > now ? 'scheduled' : 'active';
  if (left <= 48 * 3600000)
    console.warn(
      (process.env.GITHUB_ACTIONS ? '::warning::' : 'Warning: ') +
        ch.id +
        ' ' +
        (left <= 0 ? 'expired' : 'expires within 48h'),
    );
  if (action !== 'validate')
    console.log(
      ch.id,
      ch.type,
      state,
      ch.expiresAt ?? 'permanent',
      left > 0 && Number.isFinite(left) ? Math.ceil(left / 3600000) + 'h remaining' : '',
    );
}
