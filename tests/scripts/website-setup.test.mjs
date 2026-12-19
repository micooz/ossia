import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { basename, dirname } from 'node:path';

import { build } from 'vite-plus';
import { test } from 'vite-plus/test';

test('the website publishes the complete setup Skill at its root', async () => {
  const path = 'skills/ossia-setup/SKILL.md';
  const source = await readFile(path);
  const bundle = await build({
    root: 'website',
    logLevel: 'silent',
    build: { write: false },
  });
  const skill = bundle.output.find((file) => file.fileName === 'SETUP.md');
  assert.equal(skill?.type, 'asset');
  const translations = JSON.parse(await readFile('website/assets/translations.json', 'utf8'));
  for (const prompt of Object.values(translations['setup.prompt'])) {
    assert.ok(prompt.includes(`https://ossia.apporz.com/${skill.fileName}`));
  }
  const published = Buffer.from(skill.source);
  assert.deepEqual(published, source);
  const [header, body] = published.toString('utf8').split('\n---\n');
  assert.ok(body && header.startsWith('---\n'));
  assert.ok(header.split('\n').includes(`name: ${basename(dirname(path))}`));
});
