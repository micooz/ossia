import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { test, vi } from 'vite-plus/test';

import { prune } from '../../../scripts/maintenance/prune-local-data.mjs';

function fixture({ onTestFinished }) {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'ossia-prune-'));
  onTestFinished(() => fs.rmSync(base, { recursive: true, force: true }));
  const now = new Date(2027, 0, 1, 1);
  function write(name, age = 40) {
    const file = path.join(base, name);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, 'data');
    const modified = new Date(2027, 0, 1 - age, 23);
    fs.utimesSync(file, modified, modified);
    return file;
  }
  return { base, write, run: (options) => prune(base, { now, ...options }) };
}

test('previews then removes expired tasks, notes and transient outputs once', (ctx) => {
  const { write, run } = fixture(ctx);
  const expired = [
    write('.docs/2026-12-18/a/03b-Rhythm-Backup.musicxml/render.log'),
    write('.docs/2026-12-02/old.md'),
    write('.bench/2026-12-10/a/artifacts/output', 7),
    write('.bench/2026-12-10/a/tmp/output', 3),
  ];
  const retained = [
    write('.docs/2026-12-03/new.md'),
    write('.docs/2026-12-19/b/output'),
    write('.bench/2026-12-10/a/report', 1),
    write('.bench/2026-12-10/b/tmp/output', 2),
    write('.bench/2026-12-10/b/artifacts/output', 6),
  ];
  assert.equal(run().bytes, 16);
  assert.ok(expired.every((file) => fs.existsSync(file)));
  assert.equal(run({ apply: true }).entries.length, 4);
  assert.ok(expired.every((file) => !fs.existsSync(file)));
  assert.ok(retained.every((file) => fs.existsSync(file)));
  assert.equal(run().bytes, 0);
});

test('pins only the containing tree, including a task or its nested repository', (ctx) => {
  const { write, run } = fixture(ctx);
  const protectedFiles = [];
  for (const marker of ['.active', '.keep', '.lock', '.git']) {
    const task = '.docs/2026-12-01/task' + marker;
    protectedFiles.push(write(task + '/' + marker), write(task + '/tmp/a'));
    const nested = '.docs/2026-12-01/other' + marker;
    protectedFiles.push(write(nested + '/private/' + marker), write(nested + '/private/report'));
    write(nested + '/tmp/a');
  }
  assert.equal(run({ apply: true }).entries.length, 4);
  assert.ok(protectedFiles.every((file) => fs.existsSync(file)));
});

test('retains databases, sidecars and backups while pruning expired siblings', (ctx) => {
  const { write, run } = fixture(ctx);
  const task = '.bench/2026-12-01/a/';
  const kept = [
    'data.sqlite',
    'data.sqlite-wal',
    'data.sqlite-shm',
    'data.db-journal',
    'data.sqlite3',
    'backup.zip',
    'backup.musicxml',
    'original.bak',
  ].map((name) => write(task + name));
  kept.push(write(task + 'home/library.sqlite'), write(task + 'home/documents/score.ly'));
  const temp = write(task + 'old.txt');
  assert.equal(run({ apply: true }).entries.length, 1);
  assert.ok(!fs.existsSync(temp));
  assert.ok(kept.every((file) => fs.existsSync(file)));
});

test('applies short lifetimes independently inside a recent task', (ctx) => {
  const { write, run } = fixture(ctx);
  const task = '.docs/2026-12-01/task/';
  const kept = [
    'report',
    'tmp/pinned/.keep',
    'tmp/pinned/file',
    'artifacts/db.sqlite',
    'artifacts/old',
  ].map((name) => write(task + name, 1));
  const old = write(task + 'tmp/cache', 3);
  assert.equal(run({ apply: true }).entries.length, 1);
  assert.ok(!fs.existsSync(old));
  assert.ok(kept.every((file) => fs.existsSync(file)));
});

test('preserves links and local targets across scopes without following directory links', (ctx) => {
  const { base, write, run } = fixture(ctx);
  const target = write('.docs/2026-12-01/other/linked/result');
  const outside = write('.bench/public/history/result');
  write('.bench/2026-02-30/test/result');
  const old = write('.docs/2026-12-01/link/report');
  fs.symlinkSync(path.dirname(target), path.join(base, '.bench/public/history/data'), 'junction');
  fs.symlinkSync(path.dirname(outside), path.join(base, '.docs/2026-12-01/link/data'), 'junction');
  fs.symlinkSync(path.dirname(outside), path.join(base, '.bench/2026-11-01'), 'junction');
  assert.equal(run({ scope: 'docs', apply: true }).entries.length, 1);
  assert.ok(!fs.existsSync(old));
  assert.equal(run().entries.length, 0);
  assert.ok(fs.existsSync(target) && fs.existsSync(outside));
});

test('validates scope and days and honors fresh activity', (ctx) => {
  const { write, run } = fixture(ctx);
  write('.bench/2026-12-01/a/report', 10);
  write('.docs/2026-12-01/b/report', 10);
  assert.equal(run().bytes, 0);
  assert.equal(run({ scope: 'bench', days: 10 }).bytes, 4);
  assert.throws(() => run({ days: 0 }));
  assert.throws(() => run({ scope: '..' }));
});

test('stops if an expired task changes between inspection and deletion', (ctx) => {
  const { write, run } = fixture(ctx);
  const output = write('.docs/2026-12-01/a/output');
  const original = fs.lstatSync;
  let reads = 0;
  const spy = vi.spyOn(fs, 'lstatSync').mockImplementation((file, options) => {
    if (file === output && ++reads === 2) fs.appendFileSync(output, 'new');
    return original(file, options);
  });
  try {
    assert.throws(() => run({ apply: true }), /Changed/);
    assert.equal(fs.readFileSync(output, 'utf8'), 'datanew');
  } finally {
    spy.mockRestore();
  }
});
