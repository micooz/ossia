import { createHash } from 'node:crypto';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { parseTag } from '../release/version.mjs';

const ui = fileURLToPath(new URL('../../packages/ui/', import.meta.url));
const { zipSync } = createRequire(path.join(ui, 'package.json'))('fflate');
const audio = path.join(ui, 'public/audio');
const lock = fileURLToPath(new URL('./sounds.json', import.meta.url));
const catalog = JSON.parse(fs.readFileSync(path.join(audio, 'manifest.json'), 'utf8'));
const sha = (bytes) => createHash('sha256').update(bytes).digest('hex');

function readSound(id) {
  const bank = catalog.instruments[id];
  const files = new Map();
  files.set(
    'manifest.json',
    Buffer.from(JSON.stringify({ version: 1, instruments: { [id]: bank } })),
  );
  for (const name of [
    ...bank.samples.flatMap(({ ogg, mp3 }) => [ogg, mp3]),
    ...(bank.notice ? [bank.notice] : []),
    ...(bank.sources ?? []).map(({ notice }) => notice),
  ]) {
    if (!name.startsWith(id + '/') || name.includes('..') || name.includes('\\'))
      throw new Error('Invalid sample path ' + name);
    const bytes = fs.readFileSync(path.join(audio, name));
    if (!bytes.length) throw new Error('Empty sound file ' + name);
    files.set(name, bytes);
  }
  const contents = createHash('sha256');
  const entries = {};
  let unpacked = 0;
  for (const name of [...files.keys()].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))) {
    const bytes = files.get(name);
    contents.update(name).update('\0').update(sha(bytes));
    unpacked += bytes.length;
    entries[name] = bytes;
  }
  return { id, entries, unpacked, digest: contents.digest('hex') };
}

/** Build the same ZIP across time zones, platforms and release targets. */
function compressSound({ id, entries, unpacked, digest }) {
  const zip = zipSync(entries, { level: 6, mtime: new Date(2000, 0, 1) });
  const revision = digest.slice(0, 16);
  return {
    zip,
    metadata: {
      id,
      revision,
      digest,
      unpacked,
      size: zip.length,
      sha256: sha(zip),
      file: `ossia-sound-${id}-${revision}.zip`,
    },
  };
}

/** Build one instrument archive and its release metadata. */
export function soundPack(id) {
  return compressSound(readSound(id));
}

/** Preserve old revisions so an existing installation keeps working until the user updates it. */
export function soundReleases() {
  return JSON.parse(fs.readFileSync(lock, 'utf8'));
}

export function buildPacks(output, { tag, refresh = false, releaseOnly = false } = {}) {
  if (tag) parseTag(tag);
  const releases = fs.existsSync(lock) ? soundReleases() : [];
  const assets = [];
  for (const id of Object.keys(catalog.instruments).filter((id) => id !== 'piano')) {
    const sound = readSound(id);
    const previous = releases.findLast((entry) => entry.id === id);
    // Check the sources even for reused sounds, but only compress archives we ship.
    if (releaseOnly && previous?.digest === sound.digest && previous.tag !== tag) continue;
    const { zip, metadata } = compressSound(sound);
    let current = previous;
    if (previous?.digest !== metadata.digest) {
      if (!refresh || !tag) throw new Error('Refresh sound lock for ' + id);
      const reused = releases.find((entry) => entry.digest === metadata.digest);
      current = reused ?? { ...metadata, tag };
      releases.push(current);
    }
    if (Object.entries(metadata).some(([key, value]) => current[key] !== value))
      throw new Error('Sound archive mismatch for ' + id);
    if (releaseOnly && current.tag !== tag) continue;
    if (output) {
      fs.mkdirSync(output, { recursive: true });
      fs.writeFileSync(path.join(output, current.file), zip);
    }
    assets.push(current.file);
  }
  if (refresh) fs.writeFileSync(lock, JSON.stringify(releases, null, 2) + '\n');
  return assets;
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const [output, tag] = process.argv.slice(2);
  console.log(buildPacks(output, { tag, refresh: Boolean(tag) }));
}
