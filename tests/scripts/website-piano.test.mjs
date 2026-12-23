import assert from 'node:assert/strict';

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

test('both piano pages ship with local audio, scores, and reciprocal language links', async () => {
  const { output } = await build({ root: 'website', logLevel: 'silent', build: { write: false } });
  const files = new Map(output.map((file) => [file.fileName, file]));
  for (const [page, lang, other] of [
    ['piano.html', 'en', 'piano-zh.html'],
    ['piano-zh.html', 'zh-CN', 'piano.html'],
  ]) {
    assert.ok(files.has(page), page);
    const html = parse(String(files.get(page).source));
    assert.equal(elements(html, 'html')[0].lang, lang);
    const links = elements(html, 'link');
    assert.equal(
      links.find((link) => link.rel === 'canonical').href,
      'https://ossia.apporz.com/' + page,
    );
    assert.deepEqual(
      links
        .filter((link) => link.rel === 'alternate')
        .map((link) => link.href)
        .sort((a, b) => a.localeCompare(b)),
      ['https://ossia.apporz.com/piano-zh.html', 'https://ossia.apporz.com/piano.html'],
    );
    const image = elements(html, 'meta').find((tag) => tag.property === 'og:image');
    const preview = new URL(image.content);
    assert.equal(preview.origin, 'https://ossia.apporz.com');
    assert.ok(files.has(preview.pathname.slice(1)));
    const anchors = elements(html, 'a');
    assert.ok(anchors.some((link) => link.href.endsWith(other)));
    const audio = elements(html, 'audio');
    assert.equal(audio.length, 2);
    assert.equal(new Set(audio.map((item) => item.src)).size, 2);
    const score = anchors.find((link) => link.download === 'paper-boats.ly');
    assert.ok(score);
    for (const url of [
      ...audio.map((item) => item.src),
      score.href,
      ...elements(html, 'img').map((img) => img.src),
    ]) {
      assert.ok(files.has(url.replace(/^\.\//, '')), url);
    }
  }
});
