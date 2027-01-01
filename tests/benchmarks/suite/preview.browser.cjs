// Exercise two real runs of the same four-route profile over file://.
const assert = require('node:assert/strict');
const { resolve } = require('node:path');
const { pathToFileURL } = require('node:url');
const { chromium } = require(
  require.resolve('@playwright/test', { paths: [resolve('packages/desktop')] }),
);

async function check() {
  const browser = await chromium.launch({ channel: 'chrome' });
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 960 } });
    page.setDefaultTimeout(6000);
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('request', (r) => {
      if (/^https?:/.test(r.url())) errors.push(r.url());
    });
    await page.goto(pathToFileURL(resolve(process.argv[2])).href + '?scope=daily');
    const run = await page.evaluate(() => {
      const runs = catalog[document.querySelector('#scope').value].runs;
      return runs.at(-1);
    });
    const row = (route) => run.rows.find((r) => r.group[0] === route && r.ok);
    const home = page.url();
    const detail = (route) => new URL(run.href + '#case-' + row(route).index, home).href;
    const ready = () =>
      page.waitForFunction(
        () =>
          document.querySelectorAll('.paper img').length >= 2 &&
          [...document.querySelectorAll('.paper img')].every((img) => img.naturalWidth > 0),
      );
    const assertPlaying = async (time) =>
      page.waitForFunction((t) => Number(document.querySelector('#seek')?.value) > t, time);
    assert.equal(await page.locator('.paper').count(), 0);
    await page.locator('.note').first().click();
    await ready();
    await page.locator('[data-act=in]').first().click();
    assert.deepEqual(await page.locator('[data-act=fit]').allTextContents(), ['125%', '125%']);
    await page.uncheck('#linkzoom');
    await page.locator('[data-act=out]').first().click();
    assert.deepEqual(await page.locator('[data-act=fit]').allTextContents(), ['100%', '125%']);
    await page.click('[data-mode=ref]');
    await ready();
    const next = page.locator('[data-act=next]').first();
    if (await next.isEnabled()) {
      await next.click();
      assert.match(await page.locator('[data-act=page]').first().textContent(), /^2 /);
      for (const pane of (await page.locator('.mediaPane').all()).slice(1)) {
        assert.match(await pane.locator('[data-act=page]').textContent(), /^2 /);
        if ((await pane.locator('[data-act=page]').textContent()).endsWith('/ 1'))
          assert.match(await pane.locator('.paper').textContent(), /没有第 2 页/);
      }
      await page.locator('[data-act=prev]').first().click();
    }
    await page.click('[data-mode=pair]');
    await ready();
    await page.click('#play');
    await assertPlaying(0.25);
    const at = Number(await page.inputValue('#seek'));
    await page.click('[data-track="1"]');
    await assertPlaying(at + 0.15);
    await page.selectOption('#speed', '1.5');
    await assertPlaying(at + 0.35);
    await page.click('[data-panel=rating]');
    assert.equal(await page.getAttribute('#play', 'aria-label'), '播放');
    await page.click('[data-panel=diagnosis]');
    assert.equal(await page.locator('#diagnosis pre').count(), 2);
    await page.keyboard.press('Escape');
    await page.locator('#metrics tbody button').first().click();
    await page.locator('#drawer tbody button').first().click();
    await page.click('#back');
    await page.keyboard.press('Escape');
    for (const route of ['omr', 'midi', 'audio', 'musicxml']) {
      await page.goto(detail(route));
      await page.waitForFunction(
        (index) => document.getElementById('drawerTitle').textContent === index,
        row(route).case,
      );
      await page.waitForFunction(
        () => document.querySelector('.mediaPane:last-child img')?.naturalWidth > 0,
      );
      if (route === 'audio' || route === 'midi') await page.waitForSelector('canvas');
      else await ready();
      await page.click('#play');
      await assertPlaying(0.15);
      if (route === 'audio') {
        await page.locator('#seek').fill('2');
        await page.locator('.listenTracks button').filter({ hasText: '转写 MIDI' }).click();
        await assertPlaying(2.05);
        await page.locator('.listenTracks button').filter({ hasText: '原始输入' }).click();
        await assertPlaying(2.2);
      }
      await page.click('#expand');
      assert.ok(await page.locator('.caseView.expanded').count());
      await page.click('#close');
      await page.waitForSelector('dialog:not([open])', { state: 'attached' });
    }
    await page.click('[data-tab=case-view]');
    await page.selectOption('#route', 'musicxml');
    await page.locator('#rows tbody button').first().click();
    await page.keyboard.press('ArrowRight');
    assert.match(await page.textContent('.caseNav small'), /^2 /);
    await page.setViewportSize({ width: 375, height: 810 });
    assert.ok(await page.locator('dialog').evaluate((d) => d.scrollWidth <= d.clientWidth + 1));
    await page.keyboard.press('Escape');
    assert.equal(await page.inputValue('#route'), 'musicxml');
    assert.deepEqual(errors, []);
    console.log('Offline preview, navigation, audio and comparison passed');
  } finally {
    await browser.close();
  }
}
check().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
