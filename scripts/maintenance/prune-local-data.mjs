import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual, parseArgs } from 'node:util';

const root = path.resolve(import.meta.dirname, '../..');
// An Ossia library references sibling snapshots, imports and document files.
const markers = ['.keep', '.active', '.git', '.lock', 'library.sqlite'];
const scopes = ['docs', 'bench'];

function localDay(date) {
  return Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86400000;
}

function validDate(name) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(name)) return false;
  const date = new Date(name);
  return Number.isFinite(date.getTime()) && date.toISOString().startsWith(name);
}

// Collect destinations before planning either scope. Never descend through links.
function linkTargets(base, device) {
  const targets = new Set();
  function visit(dir) {
    if (!directory(dir, device)) return;
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const file = path.join(dir, entry.name);
      if (entry.isSymbolicLink()) {
        targets.add(path.resolve(dir, fs.readlinkSync(file)));
      } else if (entry.isDirectory() && entry.name !== '.git') visit(file);
    }
  }
  for (const group of scopes) visit(path.join(base, '.' + group));
  return targets;
}

function inspect(file, device, targets, skipped) {
  const stat = fs.lstatSync(file);
  const name = path.basename(file);
  const folder = stat.isDirectory();
  // MusicXML corpus tools use the input filename as a results directory.
  if (
    stat.dev !== device ||
    (!folder && !stat.isFile()) ||
    targets.has(file) ||
    /\.bak$|\.(sqlite3?|db)(?:-(?:wal|shm|journal)|\.lock)?$/i.test(name) ||
    (/backup/i.test(name) && !(folder && /\.musicxml$/i.test(name))) ||
    (folder && pinned(file))
  ) {
    skipped.push(file);
    return null;
  }
  const item = {
    file,
    folder,
    ino: stat.ino,
    changed: stat.ctimeMs,
    bytes: stat.size,
    latest: stat.mtimeMs,
    children: [],
    partial: false,
  };
  if (!folder) return item;
  item.bytes = 0;
  let latest = -Infinity;
  for (const child of fs.readdirSync(file)) {
    const data = inspect(path.join(file, child), device, targets, skipped);
    if (!data || data.partial) item.partial = true;
    if (!data) continue;
    item.children.push(data);
    item.bytes += data.bytes;
    if (child !== '.DS_Store') latest = Math.max(latest, data.latest);
  }
  if (Number.isFinite(latest)) item.latest = latest;
  return item;
}

// A protected descendant prevents removal of its ancestors. Emit only the
// largest eligible subtrees so removal never traverses a protected entry.
function* removable(item) {
  if (!item.partial) yield item;
  else for (const child of item.children) yield* removable(child);
}

function removeChecked(item, base, device, targets) {
  let dir = base;
  const relative = path.relative(base, path.dirname(item.file));
  for (const part of relative.split(path.sep)) {
    dir = path.join(dir, part);
    if (!directory(dir, device) || pinned(dir)) throw new Error('Changed: ' + dir);
  }
  const current = inspect(item.file, device, targets, []);
  if (!current || current.partial || !isDeepStrictEqual(current, item))
    throw new Error('Changed: ' + item.file);
  fs.rmSync(item.file, { recursive: true });
}

function directory(file, device) {
  const stat = fs.lstatSync(file, { throwIfNoEntry: false });
  return stat?.isDirectory() && stat.dev === device;
}

function pinned(dir) {
  return markers.some((name) => fs.lstatSync(path.join(dir, name), { throwIfNoEntry: false }));
}

/** Preview or prune dated local tasks. Use a fixed local calendar day for the entire run. */
export function prune(base, { scope, days = 14, apply = false, now = new Date() } = {}) {
  if (scope !== undefined && !scopes.includes(scope)) throw new Error('Invalid scope');
  if (!Number.isSafeInteger(days) || days < 1) throw new Error('Expected positive integer days');
  base = path.resolve(base);
  const device = fs.lstatSync(base).dev;
  const destinations = linkTargets(base, device);
  const protectedPaths = [];
  const today = localDay(now);
  const entries = [];
  const skipped = [];
  const relative = (file) => path.relative(base, file);

  for (const group of scope ? [scope] : scopes) {
    const home = path.join(base, '.' + group);
    if (!directory(home, device) || pinned(home) || destinations.has(home)) {
      skipped.push(relative(home));
      continue;
    }
    for (const date of fs.readdirSync(home)) {
      const dir = path.join(home, date);
      if (!validDate(date) || !directory(dir, device) || pinned(dir) || destinations.has(dir)) {
        skipped.push(relative(dir));
        continue;
      }
      const start = Date.parse(date) / 86400000;
      const age = (item) => today - Math.max(start, localDay(new Date(item.latest)));
      for (const name of fs.readdirSync(dir)) {
        const task = path.join(dir, name);
        const folder = directory(task, device);
        if (name.startsWith('.') || (!folder && !(group === 'docs' && name.endsWith('.md')))) {
          skipped.push(relative(task));
          continue;
        }
        const item = inspect(task, device, destinations, protectedPaths);
        if (!item) continue;
        const candidates =
          age(item) >= (folder ? days : 30)
            ? [item]
            : item.children.filter((child) => {
                const name = path.basename(child.file);
                const limit = name === 'tmp' ? 3 : name === 'artifacts' ? 7 : Infinity;
                return child.folder && age(child) >= limit;
              });
        for (const candidate of candidates) {
          for (const data of removable(candidate)) {
            if (apply) removeChecked(data, base, device, destinations);
            entries.push({ path: relative(data.file), bytes: data.bytes, days: age(data) });
          }
        }
      }
      if (apply && directory(dir, device) && !fs.readdirSync(dir).length) fs.rmdirSync(dir);
    }
  }
  for (const file of protectedPaths) skipped.push(relative(file));
  entries.sort((a, b) => b.bytes - a.bytes);
  return { apply, bytes: entries.reduce((sum, entry) => sum + entry.bytes, 0), entries, skipped };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { values } = parseArgs({
    options: {
      apply: { type: 'boolean' },
      json: { type: 'boolean' },
      scope: { type: 'string' },
      days: { type: 'string', default: '14' },
    },
  });
  const report = prune(root, { ...values, days: Number(values.days) });
  if (values.json) console.log(JSON.stringify(report, null, 2));
  else {
    const size = (bytes) => (bytes / 2 ** 20).toFixed(1) + ' MiB';
    for (const entry of report.entries)
      console.log(size(entry.bytes), entry.days + 'd', entry.path);
    console.log(
      report.apply ? 'Removed' : 'Dry run',
      report.entries.length,
      'entries,',
      size(report.bytes),
      'logical size',
    );
    console.log(report.skipped.length, 'unmanaged or protected paths. Use --json for details.');
  }
}
