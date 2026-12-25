import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

import { parse } from 'parse5';
import { build } from 'vite-plus';
import { test } from 'vite-plus/test';

test('every website translation has a binding and both languages', async () => {
  const { output } = await build({ root: 'website', logLevel: 'silent', build: { write: false } });
  const messages = JSON.parse(await readFile('website/assets/translations.json', 'utf8'));
  const referenced = new Set();
  let mains = 0;
  function visit(node) {
    if (node.tagName === 'main') mains++;
    for (const attribute of node.attrs ?? []) {
      if (['data-i18n', 'data-i18n-alt', 'data-i18n-aria-label'].includes(attribute.name)) {
        referenced.add(attribute.value);
        const message = messages[attribute.value];
        assert.ok(message, `Missing translation: ${attribute.value}`);
        assert.ok(message.en && message.zh, `Incomplete translation: ${attribute.value}`);
      }
    }
    for (const child of node.childNodes ?? []) visit(child);
  }
  for (const name of [
    'index.html',
    'cases/index.html',
    'scores/index.html',
    'download/index.html',
  ]) {
    const entry = output.find((file) => file.fileName === name);
    assert.ok(entry, name);
    mains = 0;
    visit(parse(String(entry.source)));
    assert.equal(mains, 1, name);
  }
  const compare = (a, b) => a.localeCompare(b);
  assert.deepEqual([...referenced].sort(compare), Object.keys(messages).sort(compare));
});
