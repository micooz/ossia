import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

import { parse } from 'parse5';
import { build } from 'vite-plus';
import { test } from 'vite-plus/test';

function elements(node, tag) {
  const matches =
    node.tagName === tag
      ? [Object.fromEntries(node.attrs.map(({ name, value }) => [name, value]))]
      : [];
  return matches.concat((node.childNodes ?? []).flatMap((child) => elements(child, tag)));
}

test('the home page links to a catalog of self-contained scores', async () => {
  const { output } = await build({ root: 'website', logLevel: 'silent', build: { write: false } });
  const files = new Map(output.map((file) => [file.fileName, file]));
  const html = (path) => parse(String(files.get(path).source));
  const site = new URL('https://example.org/subdirectory/');
  const links = elements(html('index.html'), 'a');
  assert.ok(links.some((link) => link['data-nav'] === 'scores' && link.href === './scores/'));
  assert.ok(links.some((link) => link.class?.includes('button') && link.href === './scores/'));
  assert.ok(!files.has('scores/_viewer/index.html'));
  const catalog = html('scores/index.html');
  const cards = elements(catalog, 'a').filter((link) => link.class === 'score');
  assert.ok(cards.some((link) => link.href === './paper-boats/'));
  const previews = elements(catalog, 'img').filter((img) => img.loading === 'lazy');
  assert.equal(previews.length, cards.length);
  for (const [i, card] of cards.entries()) {
    const page = new URL(card.href, new URL('scores/', site));
    const preview = new URL(previews[i].src, new URL('scores/', site));
    assert.equal(preview.pathname, page.pathname + 'pages/1.svg');
    const directory = page.pathname.slice(site.pathname.length);
    const entry = html(directory + 'index.html');
    const manifest = JSON.parse(
      await readFile('website/public/' + directory + 'manifest.json', 'utf8'),
    );
    assert.equal(elements(entry, 'title')[0]['data-zh'], manifest.title.zh + ' · Ossia');
    assert.equal(
      elements(entry, 'link').find((link) => link.rel === 'canonical').href,
      'https://ossia.apporz.com/' + directory,
    );
    const modules = elements(entry, 'script').filter((script) => script.type === 'module');
    assert.ok(modules.length);
    for (const { src } of modules) {
      const module = new URL(src, page);
      assert.equal(module.origin, site.origin);
      assert.ok(files.has(module.pathname.slice(site.pathname.length)));
    }
    assert.equal(elements(entry, 'audio').length, 0);
  }
  assert.ok(!files.has('assets/piano/paper-boats.ly'));
  const audio = JSON.parse(Buffer.from(files.get('audio/manifest.json').source).toString());
  assert.ok(audio.instruments.piano.samples.length);
  for (const sample of audio.instruments.piano.samples) {
    assert.ok(files.has('audio/' + sample.ogg));
    assert.ok(files.has('audio/' + sample.mp3));
  }
});
