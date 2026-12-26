import { createHash } from 'node:crypto';
import {
  existsSync,
  mkdirSync,
  lstatSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

import { playbackInstrument } from '../../packages/ossia-score-viewer/src/utils/playbackSounds.ts';
import { publicSvg } from './svg.mjs';

// Filter order and localized labels for score formats.
export const scoreCategories = {
  piano: { zh: '钢琴谱', en: 'Piano' },
  guitar: { zh: '吉他谱', en: 'Guitar' },
  jianpu: { zh: '简谱', en: 'Jianpu' },
  ensemble: { zh: '合奏谱', en: 'Ensemble' },
};

const scoreRoot = fileURLToPath(new URL('../../website/public/scores/', import.meta.url));
const audioRoot = fileURLToPath(new URL('../../packages/ui/public/audio/', import.meta.url));
const json = (file) => JSON.parse(readFileSync(file, 'utf8'));
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');

function checkSlug(slug) {
  if (!slug || slug.length > 128 || !/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(slug))
    throw new Error('Invalid score slug');
}

function banks(playback) {
  return [...new Set([...playback.notes, ...playback.parts].map((item) => item.instrument))].sort(
    (a, b) => a.localeCompare(b, 'en'),
  );
}

function checkRender(render, geometry, playback) {
  const { manifest, renderKey } = render;
  if (
    !renderKey ||
    !manifest.sourceHash ||
    [geometry, playback].some(
      (data) => data.renderKey !== renderKey || data.sourceHash !== manifest.sourceHash,
    )
  ) {
    throw new Error('Geometry, playback and pages must belong to one render');
  }
  if (
    !manifest.pages.length ||
    geometry.pages.length !== manifest.pages.length ||
    manifest.pages.some(({ page }, i) => page !== i + 1 || geometry.pages[i].page !== page)
  ) {
    throw new Error('Missing or mismatched score pages');
  }
  if (!playback.notes.length || !(playback.durationSeconds > 0))
    throw new Error('Empty score playback');
}

function revision(files) {
  return digest(JSON.stringify([...files].map(([name, content]) => [name, digest(content)])));
}

function nonempty(value) {
  return typeof value === 'string' && value.trim().length > 0;
}

function bilingual(value) {
  return ['zh', 'en'].every((key) => nonempty(value?.[key]));
}

function sourceLink(value) {
  if (typeof value !== 'string' || !URL.canParse(value)) return false;
  const url = new URL(value);
  return url.protocol === 'https:' && !url.username && !url.password;
}

function validRights(rights) {
  const license = rights?.license;
  return (
    rights?.composition === 'public-domain' &&
    nonempty(rights.edition) &&
    sourceLink(rights.sourceUrl) &&
    bilingual(rights.adaptation) &&
    (license === undefined ||
      (nonempty(license?.credit) && nonempty(license.name) && sourceLink(license.url)))
  );
}

function checkSource(bytes, manifest, playback) {
  const source = manifest.import;
  const hash = digest(bytes);
  if (
    bytes.byteLength > 16 * 1024 * 1024 ||
    source?.source !== 'score.ly' ||
    source.sourceHash !== hash ||
    hash !== manifest.render.manifest.sourceHash ||
    !source.instruments ||
    typeof source.instruments !== 'object' ||
    Array.isArray(source.instruments) ||
    Object.entries(source.instruments).some(
      ([id, sound]) => !playback.parts.some((part) => part.id === id && part.instrument === sound),
    )
  )
    throw new Error('Source or instrument mismatch: ' + manifest.slug);
  const text = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  if (!text.trim() || /\\include\b|[a-z]:\\|\0/i.test(text))
    throw new Error('Expected a self-contained LilyPond source');
}

function readScore(root, slug) {
  checkSlug(slug);
  const folder = join(root, slug);
  const manifest = json(join(folder, 'manifest.json'));
  const entries = readdirSync(folder, { recursive: true, withFileTypes: true });
  if (entries.some((entry) => entry.isSymbolicLink()))
    throw new Error('Symbolic links are not public resources');
  const metadata = manifest.render?.manifest;
  if (
    metadata?.pdf ||
    metadata?.midi ||
    metadata?.diagnostics?.length ||
    metadata?.formatErrors?.length
  )
    throw new Error('Private render data in public manifest');

  if (
    manifest.schemaVersion !== 1 ||
    manifest.slug !== slug ||
    !bilingual(manifest.title) ||
    'category' in manifest ||
    (manifest.rights !== undefined &&
      (!bilingual(manifest.author) || !validRights(manifest.rights))) ||
    (manifest.categories !== undefined &&
      (!Array.isArray(manifest.categories) ||
        manifest.categories.some(
          (key) => typeof key !== 'string' || !Object.hasOwn(scoreCategories, key),
        ) ||
        new Set(manifest.categories).size !== manifest.categories.length)) ||
    (manifest.order !== undefined &&
      (!Number.isSafeInteger(manifest.order) || manifest.order < 0)) ||
    (manifest.source !== undefined && !bilingual(manifest.source)) ||
    (manifest.subtitle !== undefined && !bilingual(manifest.subtitle)) ||
    (manifest.description !== undefined && !bilingual(manifest.description)) ||
    (manifest.author !== undefined && !bilingual(manifest.author))
  ) {
    throw new Error('Invalid score manifest: ' + slug);
  }
  const files = new Map();
  for (const path of ['geometry.json', 'playback.json'])
    files.set(path, readFileSync(join(folder, path)));
  const playback = JSON.parse(files.get('playback.json'));
  checkRender(manifest.render, JSON.parse(files.get('geometry.json')), playback);
  if (JSON.stringify(banks(playback)) !== JSON.stringify(manifest.instruments))
    throw new Error('Instrument mismatch: ' + slug);
  for (const { page, path, sha256, bytes } of manifest.render.manifest.pages) {
    if (path !== 'pages/' + page + '.svg') throw new Error('Invalid page path');
    const svg = readFileSync(join(folder, path));
    if (
      svg.length !== bytes ||
      digest(svg) !== sha256 ||
      publicSvg(svg.toString()) !== svg.toString()
    ) {
      throw new Error('Invalid score page: ' + path);
    }
    files.set(path, svg);
  }
  // The public revision keys browser annotations. Changing distribution rights alone
  // must not invalidate practice memory for an otherwise identical engraving.
  if (revision(files) !== manifest.revision) throw new Error('Score revision mismatch: ' + slug);
  if ('import' in manifest) {
    const source = readFileSync(join(folder, 'score.ly'));
    checkSource(source, manifest, playback);
    files.set('score.ly', source);
  }
  for (const content of [JSON.stringify(manifest), ...files.values()]) {
    if (
      /(?:textedit|file):\/\/|\/(?:Users|home|private|tmp|var|Volumes)\/|[a-z]:\\\\|"(?:documentId|versionId|instanceId|editActivity|headVersionId|jobId|annotationRegions)"\s*:/i.test(
        content,
      )
    )
      throw new Error('Private data in score: ' + slug);
  }
  const expected = new Set(['manifest.json', 'pages', ...files.keys()]);
  if (
    entries.some(
      (entry) =>
        !expected.has(relative(folder, join(entry.parentPath, entry.name)).replaceAll('\\', '/')),
    )
  )
    throw new Error('Unexpected public score files: ' + slug);
  return manifest;
}

/** Read and validate the complete published collection before exposing it to the site. */
export function readScores(root = scoreRoot) {
  const entries = readdirSync(root, { withFileTypes: true });
  if (entries.some((entry) => !entry.isDirectory()))
    throw new Error('Only public score directories are allowed');
  return entries
    .map((entry) => readScore(root, entry.name))
    .sort((a, b) => (b.order ?? -1) - (a.order ?? -1) || a.slug.localeCompare(b.slug, 'en'));
}

/** Share one copy of each required bank, its metadata and notices between all examples. */
export function audioFiles(scores = readScores()) {
  const catalog = json(join(audioRoot, 'manifest.json'));
  const instruments = Object.create(null);
  const files = new Map();
  function include(path) {
    if (!path || path.includes('..') || path.includes('\\') || path.startsWith('/'))
      throw new Error('Invalid audio path');
    const key = 'audio/' + path;
    if (!files.has(key)) files.set(key, readFileSync(join(audioRoot, path)));
  }
  for (const id of new Set(scores.flatMap((score) => score.instruments))) {
    const bank = catalog.instruments[id];
    if (!bank?.samples?.length) throw new Error('Missing sample bank: ' + id);
    const sources = bank.sources ?? [bank];
    if (!sources.length) throw new Error('Missing audio sources: ' + id);
    for (const item of sources) {
      if (
        !['CC0-1.0', 'CC-BY-3.0', 'CC-BY-4.0', 'CC-BY-SA-3.0', 'University of Iowa MIS'].includes(
          item.license,
        ) ||
        !item.source ||
        (item.license !== 'CC0-1.0' && !(item.attribution || item.author))
      )
        throw new Error('Review audio license and attribution: ' + id);
      if (item.notice) include(item.notice);
    }
    if (id === 'piano') include('salamander/README');
    for (const sample of bank.samples) {
      include(sample.ogg);
      include(sample.mp3);
    }
    instruments[id] = bank;
  }
  files.set(
    'audio/manifest.json',
    Buffer.from(JSON.stringify({ version: catalog.version, instruments })),
  );
  return files;
}

/** Snapshot the selected local document's current render. Never copy its editing context. */
async function snapshot({ document, port = '3212', version }, publishSource) {
  if (!/^[0-9a-f-]{36}$/i.test(document) || !/^\d+$/.test(port))
    throw new Error('Expected --document UUID and a numeric --port');
  async function get(path) {
    const response = await fetch('http://127.0.0.1:' + port + '/api/v1/' + path, {
      redirect: 'error',
      signal: AbortSignal.timeout(30000),
    });
    if (!response.ok) throw new Error('Cannot read ' + path + ' (HTTP ' + response.status + ')');
    return response;
  }
  const doc = 'documents/' + document;
  const context = await (await get(doc + '/context')).json();
  const { render, document: state } = context;
  if (
    !render ||
    state.dirty ||
    state.documentId !== document ||
    render.manifest.sourceHash !== state.sourceHash ||
    (version && version !== state.headVersionId)
  )
    throw new Error('Expected a clean, rendered document at the selected version');
  const { renderKey, manifest } = render;
  const base = 'renders/' + renderKey + '/';
  const geometry = await (await get(base + 'geometry')).json();
  const playback = await (await get(base + 'playback')).json();
  checkRender(render, geometry, playback);
  const settings = await (await get(doc + '/settings')).json();
  for (const item of [...playback.notes, ...playback.parts]) {
    item.instrument = playbackInstrument(item.instrument, item.partId ?? item.id, settings);
  }
  // Source spans gate hit-testing. Strip source excerpts from labels but retain numerical positions.
  for (const page of geometry.pages) {
    for (const { region } of page.elements) region.label = region.elementKind ?? '';
  }
  const files = new Map([
    ['geometry.json', JSON.stringify(geometry) + '\n'],
    ['playback.json', JSON.stringify(playback) + '\n'],
  ]);
  const pages = [];
  for (const { page, sha256, bytes } of manifest.pages) {
    const raw = Buffer.from(await (await get(base + 'pages/' + page)).arrayBuffer());
    if (raw.length !== bytes || digest(raw) !== sha256)
      throw new Error('Stale or damaged page ' + page);
    const svg = publicSvg(raw.toString());
    const path = 'pages/' + page + '.svg';
    files.set(path, svg);
    pages.push({ page, path, sha256: digest(svg), bytes: Buffer.byteLength(svg) });
  }
  const { sourceHash, optionsHash } = manifest;
  const result = {
    schemaVersion: 1,
    revision: revision(files),
    instruments: banks(playback),
    render: {
      renderKey,
      manifest: {
        sourceHash,
        optionsHash,
        engineBuildId: '',
        pages,
        pdf: null,
        midi: null,
        diagnostics: [],
        formatErrors: [],
      },
    },
  };
  if (publishSource) {
    const path = state.sourcePath;
    if (!path?.endsWith(join('documents', document, 'score.ly')) || !lstatSync(path).isFile())
      throw new Error('Expected a local score.ly in the selected document');
    const bytes = readFileSync(path);
    if (digest(bytes) !== sourceHash) throw new Error('Source changed since the selected render');
    result.import = {
      source: 'score.ly',
      sourceHash,
      instruments: Object.fromEntries(
        playback.parts
          .filter((part) => settings.instruments[part.id] === part.instrument)
          .map((part) => [part.id, part.instrument]),
      ),
    };
    files.set('score.ly', bytes);
  }
  audioFiles([result]);
  return { files, result };
}

/** Validate a staged snapshot before replacing the previous complete resource directory. */
export async function publishScore(action, options, root = scoreRoot) {
  const { slug, zh, en } = options;
  checkSlug(slug);
  if (!['add', 'update'].includes(action)) throw new Error('Expected add or update');
  const target = join(root, slug);
  if ((action === 'add') === existsSync(target))
    throw new Error('Score already exists or missing for ' + action + ': ' + slug);
  const existing = action === 'update' ? readScore(root, slug) : {};
  const title = { zh: zh ?? existing.title?.zh, en: en ?? existing.title?.en };
  if (!bilingual(title)) throw new Error('Both --zh and --en titles are required');
  const mode = options.import ?? (existing.import ? 'on' : 'off');
  if (!['on', 'off'].includes(mode)) throw new Error('Expected --import on or --import off');
  const { files, result } = await snapshot(options, mode === 'on');
  delete existing.import;
  const manifest = { ...existing, ...result, slug, title };
  if (action === 'add') {
    const newest = existsSync(root) ? readScores(root)[0] : undefined;
    manifest.order = (newest?.order ?? 0) + 1;
  }
  files.set('manifest.json', JSON.stringify(manifest, null, 2) + '\n');
  mkdirSync(root, { recursive: true });
  // Keep temporary copies outside Vite's publicDir so they cannot be published mid-update.
  const temp = mkdtempSync(join(dirname(dirname(root)), '.score-'));
  const stage = join(temp, slug);
  const previous = join(temp, '.previous');
  let keepBackup = false;
  try {
    mkdirSync(join(stage, 'pages'), { recursive: true });
    for (const [path, content] of files) writeFileSync(join(stage, path), content);
    readScore(temp, slug);
    if (action === 'update') renameSync(target, previous);
    try {
      renameSync(stage, target);
    } catch (error) {
      if (existsSync(previous)) {
        keepBackup = true;
        renameSync(previous, target);
        keepBackup = false;
      }
      throw error;
    }
  } finally {
    if (!keepBackup) rmSync(temp, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: Object.fromEntries(
      ['slug', 'document', 'version', 'zh', 'en', 'port', 'import'].map((name) => [
        name,
        { type: 'string' },
      ]),
    ),
  });
  await publishScore(positionals[0], values);
}
