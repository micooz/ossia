import assert from 'node:assert/strict';

import { test } from 'vite-plus/test';

import { publicSvg } from '../../../scripts/website/svg.mjs';

test('public SVGs retain drawing identities and local references only', () => {
  const svg = publicSvg(`<svg viewBox="0 0 100 100" onload="handler()">
 <script>handler()</script>
 <style>path { fill: url(https://example.com) }</style>
 <a xlink:href="textedit://score.ly:1:2:3"><g data-ossia-graphic="note" data-ossia-source="1:2">
 <path id="local" fill="url(//example.com)" style="color:blue;stroke:url(//example.com)"/>
 <use href="#local"/><use href="//example.com"/>
 </g></a></svg>`);
  assert.match(svg, /data-ossia-graphic="note"/);
  assert.match(svg, /href="#local"/);
  assert.match(svg, /color:blue/);
  assert.doesNotMatch(svg, /example\.com|handler|textedit|data-ossia-source|script/);
  assert.equal(publicSvg(svg), svg);
  assert.throws(() => publicSvg('<p>Not a score</p>'), /Invalid score SVG/);
});
