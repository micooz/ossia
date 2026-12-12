import { expect, test } from '@playwright/test';

import { openSkills } from './skills-fixture.ts';

test('import examples show the attached file and skill name', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  for (const [title, attachment] of [
    ['import-pdf', 'input.pdf'],
    ['导入 MusicXML 文件', '校园晨曲-带歌词.musicxml'],
    ['导入 MIDI 文件', '黄昏练习-合奏.mid'],
  ] as const) {
    const row = page.getByRole('button', { name: `${title} 技能描述` }).locator('..');
    await row.locator('.skills-example-button').click();
    const demo = page.getByRole('dialog', { name: `${title}案例演示（基于真实案例简化）` });
    await expect(demo.getByText(attachment)).toBeVisible();
    await demo.getByRole('button', { name: '关闭' }).click();
  }
});

test('previews a performance video frame and its transcribed score', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  await page.getByRole('button', { name: '从演奏视频扒谱 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /从演奏视频扒谱案例演示/ });
  const video = demo.getByRole('button', { name: /Sea-of-Sorrow.*mp4/ });
  await video.click();
  const viewer = page.getByRole('dialog', { name: /Sea-of-Sorrow.*mp4/ });
  const frame = viewer.getByRole('img');
  await expect(frame).toHaveAttribute('src', /transcribe-video.*frame\.webp/);
  await frame.evaluate((img: HTMLImageElement) => img.decode());
  await viewer.getByRole('button', { name: '关闭' }).click();
  await expect(video).toBeFocused();
  const score = demo.getByRole('img', { name: '成品乐谱' });
  await expect(score).toHaveAttribute('src', /transcribe-video.*result\.webp/);
  await score.evaluate((img: HTMLImageElement) => img.decode());
});

test('previews input and exported PDF pages and returns focus', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  await page.getByRole('button', { name: 'import-pdf 技能描述' }).click();
  let demo = page.getByRole('dialog', { name: /案例演示/ });
  const input = demo.getByRole('button', { name: 'input.pdf' });
  await input.click();
  let viewer = page.getByRole('dialog', { name: 'input.pdf' });
  await expect(viewer.getByRole('img')).toHaveAttribute('src', /source-pdf-1/);
  await viewer.getByRole('button', { name: '关闭' }).click();
  await expect(input).toBeFocused();
  await demo.getByRole('button', { name: '关闭' }).click();

  await page.getByRole('button', { name: 'export-pdf 技能描述' }).click();
  demo = page.getByRole('dialog', { name: /案例演示/ });
  await demo.getByRole('button', { name: '校园晨曲-第二页.pdf' }).click();
  viewer = page.getByRole('dialog', { name: '校园晨曲-第二页.pdf' });
  await expect(viewer.getByRole('img')).toHaveAttribute('src', /page-two-pdf-1/);
  await viewer.getByRole('button', { name: '关闭' }).click();
  await demo.getByRole('button', { name: '校园晨曲-完整乐谱.pdf' }).click();
  viewer = page.getByRole('dialog', { name: '校园晨曲-完整乐谱.pdf' });
  await expect(viewer.getByRole('img')).toHaveAttribute('src', /full-pdf-1/);
  const previousPage = viewer.getByRole('button', { name: '上一页' });
  const nextPage = viewer.getByRole('button', { name: '下一页' });
  await expect(previousPage).toBeDisabled();
  await expect(viewer.getByText('1 / 2', { exact: true })).toBeVisible();
  await nextPage.focus();
  await page.keyboard.press('Enter');
  await expect(viewer.getByRole('img')).toHaveAttribute('src', /full-pdf-2/);
  await expect(nextPage).toBeDisabled();
  await expect(viewer.getByText('2 / 2', { exact: true })).toBeVisible();
  await previousPage.click();
  await expect(viewer.getByRole('img')).toHaveAttribute('src', /full-pdf-1/);
  await page.setViewportSize({ width: 800, height: 600 });
  const imageBounds = await viewer.getByRole('img').boundingBox();
  const navigationBounds = await viewer.locator('.skills-pdf-navigation').boundingBox();
  expect(imageBounds).not.toBeNull();
  expect(navigationBounds).not.toBeNull();
  expect(imageBounds!.y + imageBounds!.height).toBeLessThan(navigationBounds!.y);
});

test('shows each user image in its own turn and opens it in the image viewer', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  await page.clock.install();
  await page.getByRole('button', { name: 'import-image 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /案例演示/ });
  const composerImage = demo.locator('.skills-demo-input-attachment img');
  await expect(composerImage).toHaveAttribute('src', /photo\.webp/);
  await page.clock.fastForward(2000);
  await expect(demo.locator('.skills-demo-user').first().locator('img')).toHaveAttribute(
    'src',
    /photo\.webp/,
    { timeout: 8000 },
  );
  await expect(demo.locator('.skills-demo-response img')).toHaveCount(0);
  await page.clock.fastForward(3500);
  await expect(composerImage).toHaveAttribute('src', /handwritten-input/);
  await page.clock.fastForward(2000);
  await expect(demo.locator('.skills-demo-user').nth(1).locator('img')).toHaveAttribute(
    'src',
    /handwritten-input/,
    { timeout: 10000 },
  );
  await demo.locator('.skills-demo-user').nth(1).getByRole('button').click();
  const viewer = page.getByRole('dialog', { name: '查看大图' });
  await expect(viewer.getByRole('img')).toHaveAttribute('src', /handwritten-input/);
  await viewer.getByRole('button', { name: '关闭' }).click();
  await demo.getByRole('button', { name: '重播' }).click();
  await expect(composerImage).toHaveAttribute('src', /photo\.webp/);
});

test('shows the attachment above the input while composing and replays it', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  const row = page.getByRole('button', { name: '导入 MusicXML 文件 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const dialog = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  const attachment = dialog.getByText('校园晨曲-带歌词.musicxml');
  await expect(dialog.locator('.skills-demo-input-attachment')).toContainText(
    '校园晨曲-带歌词.musicxml',
    { timeout: 500 },
  );
  const input = dialog.locator('.skills-demo-input');
  const attachmentBox = await attachment.boundingBox();
  const inputBox = await input.boundingBox();
  expect(attachmentBox!.y + attachmentBox!.height).toBeLessThanOrEqual(inputBox!.y);
  await expect(dialog.locator('.skills-demo-user')).toContainText('校园晨曲-带歌词.musicxml', {
    timeout: 8000,
  });
  await expect(attachment).toHaveCount(1);
  await dialog.getByRole('button', { name: '重播' }).click();
  await expect(attachment).toBeVisible();
  await expect(dialog.locator('.skills-demo-user')).toHaveCount(0);
  await dialog.getByRole('button', { name: '跳过' }).click();
  await expect(dialog.locator('.skills-demo-user').first()).toContainText(
    '校园晨曲-带歌词.musicxml',
  );
  await expect(attachment).toHaveCount(1);
});

test('centers the conversation until a score result is ready', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  const row = page.getByRole('button', { name: '查找公开乐谱 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const demo = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  await expect(demo.locator('.skills-demo-browser')).toHaveCount(0);
  const area = (await demo.locator('.skills-demo').boundingBox())!;
  const chat = (await demo.locator('.skills-demo-chat').boundingBox())!;
  expect(chat.x + chat.width / 2).toBeCloseTo(area.x + area.width / 2, 0);
  await demo.getByRole('button', { name: '跳过' }).click();
  await expect(demo.locator('.skills-demo-browser')).toBeVisible();
  await demo.getByRole('button', { name: '重播' }).click();
  await expect(demo.locator('.skills-demo-browser')).toHaveCount(0);
});

test('shows non-score artifacts within the conversation', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  for (const id of ['make-score-handout', 'export-pdf']) {
    const row = page.getByRole('button', { name: `${id} 技能描述` }).locator('..');
    await row.locator('.skills-example-button').click();
    const demo = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
    await expect(demo.locator('.skills-demo-browser')).toBeVisible();
    await expect(demo.locator('.skills-demo-artifact').first()).toBeVisible();
    if (id === 'make-score-handout') {
      await demo.locator('.skills-demo-artifact').first().click();
      const image = page.getByRole('dialog', { name: '成品乐谱' });
      await expect(image.getByRole('img')).toBeVisible();
      await image.getByRole('button', { name: '关闭' }).click();
    } else {
      await expect(demo.getByText('校园晨曲-第二页.pdf')).toBeVisible();
      await expect(demo.getByText('校园晨曲-完整乐谱.pdf')).toBeVisible();
    }
    await demo.getByRole('button', { name: '关闭' }).click();
  }
});

test('shows an existing score throughout the demonstration and replay', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  await page.getByRole('button', { name: 'read-passage 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /案例演示/ });
  const image = demo.locator('.skills-demo-browser img');
  await expect(image).toBeVisible();
  await expect(image).toHaveAttribute('src', /read-passage/);
  await demo.getByRole('button', { name: '跳过' }).click();
  await expect(image).toBeVisible();
  await demo.getByRole('button', { name: '重播' }).click();
  await expect(image).toBeVisible();
});

test('shows the unmarked score before displaying the labeled harmony result', async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 1000 });
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  await page.getByRole('button', { name: 'analyze-harmony 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /案例演示/ });
  const image = demo.locator('.skills-demo-browser img');
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/input/);
  const preview = demo.locator('.skills-demo-result');
  await expect
    .poll(async () => (await image.boundingBox())!.height)
    .toBeGreaterThanOrEqual((await preview.boundingBox())!.height - 1);
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/first/, { timeout: 8000 });
  await expect(demo.locator('.skills-demo-reply')).toHaveCount(1);
  await demo.getByRole('button', { name: '跳过' }).click();
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/result/);
  await demo.getByRole('button', { name: '示例乐谱' }).first().click();
  const earlierScore = page.getByRole('dialog', { name: '成品乐谱' });
  await expect(earlierScore.getByRole('img')).toHaveAttribute(
    'src',
    /analyze-harmony\/assets\/first/,
  );
  await earlierScore.getByRole('button', { name: '关闭' }).click();
  await expect
    .poll(async () => (await image.boundingBox())!.height)
    .toBeGreaterThanOrEqual((await preview.boundingBox())!.height - 1);
  await demo.getByRole('button', { name: '重播' }).click();
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/input/);
});

test('shows the score editing effect only while a changed score is being prepared', async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  await page.getByRole('button', { name: 'analyze-harmony 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /案例演示/ });
  const image = demo.locator('.skills-demo-browser img');
  const frame = demo.locator('.agent-edit-frame');
  await expect(frame).toHaveCount(0);
  await expect(frame).toBeVisible({ timeout: 8000 });
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/input/);
  const preview = demo.locator('.skills-demo-result');
  const previewBounds = (await preview.boundingBox())!;
  const frameBounds = (await frame.boundingBox())!;
  expect(frameBounds.x).toBeCloseTo(previewBounds.x, 0);
  expect(frameBounds.y).toBeCloseTo(previewBounds.y, 0);
  expect(frameBounds.width).toBeCloseTo(previewBounds.width, 0);
  expect(frameBounds.height).toBeCloseTo(previewBounds.height, 0);
  await preview.evaluate((node) => (node.scrollTop = 100));
  await expect.poll(() => preview.evaluate((node) => node.scrollTop)).toBeGreaterThan(0);
  expect((await frame.boundingBox())!.y).toBeCloseTo(previewBounds.y, 0);
  await page.mouse.click(previewBounds.x + previewBounds.width / 2, previewBounds.y + 50);
  const enlarged = page.getByRole('dialog', { name: '成品乐谱' });
  await expect(enlarged).toBeVisible();
  await enlarged.getByRole('button', { name: '关闭' }).click();
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/first/, { timeout: 8000 });
  await expect(frame).toHaveCount(0);
  await demo.getByRole('button', { name: '下一轮' }).click();
  await expect(frame).toBeVisible({ timeout: 8000 });
  await demo.getByRole('button', { name: '跳过' }).click();
  await expect(frame).toHaveCount(0);
  await demo.getByRole('button', { name: '重播' }).click();
  await expect(frame).toHaveCount(0);
});

test('does not show an editing effect for text-only turns or reduced motion', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  await page.getByRole('button', { name: 'read-passage 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /案例演示/ });
  await expect(demo.locator('.skills-demo-waiting')).toBeVisible({ timeout: 8000 });
  await expect(demo.locator('.agent-edit-frame')).toHaveCount(0);
  await demo.getByRole('button', { name: '关闭' }).click();
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.getByRole('button', { name: 'analyze-harmony 技能描述' }).click();
  await expect(demo.locator('.agent-edit-frame')).toHaveCount(0);
  await expect(demo.locator('.skills-demo-browser img')).toHaveAttribute('src', /result/);
});

test('plays each selected turn and keeps the matching score visible', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  await page.clock.install();
  await page.getByRole('button', { name: 'analyze-harmony 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /案例演示/ });
  const image = demo.locator('.skills-demo-browser img');
  const previous = demo.getByRole('button', { name: '上一轮' });
  const next = demo.getByRole('button', { name: '下一轮' });
  await expect(previous).toBeDisabled();
  await next.click();
  await expect(demo.locator('.skills-demo-reply')).toHaveCount(1);
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/first/);
  await expect(demo.locator('.skills-demo-input-text')).not.toBeEmpty();
  await page.clock.fastForward(3300);
  await expect(demo.locator('.skills-demo-reply')).toHaveCount(2);
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/result/);
  await expect(next).toBeDisabled();
  await previous.click();
  await expect(demo.locator('.skills-demo-reply')).toHaveCount(0);
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/input/);
  await expect(demo.locator('.skills-demo-input-text')).not.toBeEmpty();
  await page.clock.fastForward(3300);
  await expect(demo.locator('.skills-demo-reply')).toHaveCount(1);
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/first/);
  await expect(previous).toBeDisabled();
  await page.clock.fastForward(2500);
  await expect(demo.locator('.skills-demo-reply')).toHaveCount(1);
  await next.click();
  await page.clock.fastForward(3300);
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/result/);
  await demo.getByRole('button', { name: '重播' }).click();
  await expect(demo.locator('.skills-demo-reply')).toHaveCount(0);
  await expect(image).toHaveAttribute('src', /analyze-harmony\/assets\/input/);
});

test('shows each exported file beneath the reply that produced it', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  await page.getByRole('button', { name: 'export-pdf 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /案例演示/ });
  await expect(demo.getByText('校园晨曲-第二页.pdf')).toBeVisible({ timeout: 8000 });
  await expect(demo.getByText('校园晨曲-完整乐谱.pdf')).toHaveCount(0);
  await demo.getByRole('button', { name: '跳过' }).click();
  const messages = demo.locator('.skills-demo-messages');
  await expect(messages.locator('.skills-demo-artifact')).toHaveText([
    '校园晨曲-第二页.pdf',
    '校园晨曲-完整乐谱.pdf',
  ]);
  await demo.getByRole('button', { name: '重播' }).click();
  await expect(messages.locator('.skills-demo-artifact')).toHaveCount(0);
});

test('plays and replays the example', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await openSkills(page);
  const row = page.getByRole('button', { name: '查找公开乐谱 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const dialog = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  await expect(dialog.getByRole('button', { name: '跳过' })).toBeVisible();
  await expect(dialog.locator('.skills-demo-input-text')).toContainText('/ossia');
  await expect(dialog.getByRole('button', { name: '发送' })).toHaveAttribute('data-state', 'ready');
  await expect(dialog.getByRole('button', { name: '发送' })).toHaveAttribute(
    'data-state',
    'loading',
    { timeout: 6000 },
  );
  await expect(dialog.locator('.skills-demo-user')).toContainText('/ossia', { timeout: 6000 });
  await expect(dialog.locator('.skills-demo-waiting')).toBeVisible();
  await expect(dialog.getByRole('button', { name: '发送' })).toHaveAttribute('data-state', 'idle');
  await expect(dialog.locator('.skills-demo-reply').first()).toBeVisible({ timeout: 8000 });
  await expect(dialog.locator('.skills-demo-user')).toHaveCount(2, { timeout: 8000 });
  await expect(dialog.locator('.skills-demo-reply')).toHaveCount(2, { timeout: 3000 });
  await expect(dialog.getByRole('img', { name: '成品乐谱' })).toBeVisible();
  await expect(dialog.locator('.skills-demo-waiting')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: '发送' })).toHaveAttribute('data-state', 'idle');
  await dialog.getByRole('button', { name: '重播' }).click();
  await expect(dialog.locator('.skills-demo-user')).toHaveCount(0);
  await expect(dialog.getByRole('img', { name: '成品乐谱' })).toHaveCount(0);
  await expect(dialog.locator('.skills-demo-score-header')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: '跳过' })).toBeVisible();
});

test('shows the score at full width and allows scrolling to the end', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const row = page.getByRole('button', { name: '查找公开乐谱 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const demo = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  const picture = demo.getByRole('img', { name: '成品乐谱' });
  await expect(picture).toBeVisible();
  const dimensions = await picture.evaluate((node: HTMLImageElement) => {
    const bounds = node.getBoundingClientRect();
    const container = node.closest('.skills-demo-result')!.getBoundingClientRect();
    return {
      width: bounds.width,
      height: bounds.height,
      naturalWidth: node.naturalWidth,
      naturalHeight: node.naturalHeight,
      containerWidth: container.width,
      containerHeight: container.height,
      imageTop: bounds.top,
      containerTop: container.top,
    };
  });
  expect(dimensions.imageTop).toBeCloseTo(dimensions.containerTop, 0);
  expect(dimensions.width).toBeCloseTo(dimensions.containerWidth, 0);
  expect(dimensions.height).toBeGreaterThan(dimensions.containerHeight);
  expect(dimensions.width / dimensions.height).toBeCloseTo(
    dimensions.naturalWidth / dimensions.naturalHeight,
    2,
  );
  const preview = demo.locator('.skills-demo-result');
  await preview.evaluate((node) => (node.scrollTop = node.scrollHeight));
  await expect.poll(() => preview.evaluate((node) => node.scrollTop)).toBeGreaterThan(0);
});

test('demo keeps the score visible and conversation scrollable', async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const row = page.getByRole('button', { name: 'import-pdf 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const preview = page.locator('.skills-demo-result');
  await expect(preview.getByRole('img')).toBeVisible();
  const messages = page.locator('.skills-demo-messages');
  await expect
    .poll(() => messages.evaluate((node) => node.scrollHeight > node.clientHeight))
    .toBe(true);
  await messages.evaluate((node) => {
    node.scrollTop = node.scrollHeight;
  });
  await expect.poll(() => messages.evaluate((node) => node.scrollTop)).toBeGreaterThan(0);
  await expect(preview).toHaveCSS('scrollbar-width', 'none');
  await expect(messages).toHaveCSS('scrollbar-width', 'none');
});

test('opens the enlarged result across the window and focuses its heading', async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const row = page.getByRole('button', { name: '查找公开乐谱 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const demo = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  await demo.getByRole('button', { name: '查看大图' }).click();
  const image = page.getByRole('dialog', { name: '成品乐谱' });
  await expect(image.getByRole('heading', { name: '成品乐谱' })).toBeFocused();
  const box = await image.boundingBox();
  expect(box!.width).toBe(1200);
  expect(box!.height).toBe(800);
  expect(box!.x).toBe(0);
  expect(box!.y).toBe(0);
  const picture = (await image.getByRole('img').boundingBox())!;
  expect(picture.x + picture.width / 2).toBeCloseTo(box!.width / 2, 0);
  expect(picture.y + picture.height / 2).toBeCloseTo(box!.height / 2, 0);
  await page.keyboard.press('Tab');
  await expect(image.getByRole('button', { name: '关闭' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(demo.getByRole('button', { name: '查看大图' })).toBeFocused();
});

test('opens and closes the result image with the dialog fallback', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { value: undefined });
  });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const row = page.getByRole('button', { name: '查找公开乐谱 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const demo = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  await demo.getByRole('button', { name: '查看大图' }).click();
  const image = page.getByRole('dialog', { name: '成品乐谱' });
  await expect(image.getByRole('img')).toBeVisible();
  await image.getByRole('button', { name: '关闭' }).click();
  await expect(image).not.toBeVisible();
  await demo.getByRole('button', { name: '关闭' }).click();
  await expect(row.locator('.skills-example-button')).toBeFocused();
});

for (const fallback of [false, true]) {
  test(`closes the enlarged image from its mask${fallback ? ' with the dialog fallback' : ''}`, async ({
    page,
  }) => {
    if (fallback) {
      await page.addInitScript(() => {
        Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { value: undefined });
      });
    }
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await openSkills(page);
    await page.getByRole('button', { name: '查找公开乐谱 技能描述' }).click();
    const demo = page.getByRole('dialog', { name: /案例演示/ });
    const open = demo.getByRole('button', { name: '查看大图' });
    await open.click();
    const enlarged = page.getByRole('dialog', { name: '成品乐谱' });
    await expect(enlarged).not.toHaveAttribute('data-tauri-drag-region');
    await enlarged.getByRole('img').click();
    await expect(enlarged).toBeVisible();
    await page.mouse.click(10, 10);
    await expect(enlarged).not.toBeVisible();
    await expect(open).toBeFocused();
    await expect(open).toHaveCSS('outline-style', 'none');
    await open.click();
    await page.mouse.click(10, 150);
    await expect(enlarged).not.toBeVisible();
  });
}

test('each built-in example opens its own result image', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const examples = page.locator('.skills-example-button');
  await expect(examples).toHaveCount(18);
  const sources = new Set<string>();
  for (const example of await examples.all()) {
    await example.click();
    const dialog = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
    const result = dialog.getByRole('img', { name: '成品乐谱' }).first();
    if (await result.count()) {
      await expect
        .poll(() => result.evaluate((img: HTMLImageElement) => img.naturalWidth))
        .toBeGreaterThan(0);
      sources.add((await result.getAttribute('src')) ?? '');
    } else {
      await expect(dialog.locator('.skills-demo-artifact').first()).toBeVisible();
    }
    await page.keyboard.press('Escape');
    await expect(dialog).not.toBeVisible();
  }
  expect(sources.size).toBeGreaterThan(0);
});

test('renders the minimum desktop size in both themes and languages', async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await page.emulateMedia({ colorScheme: 'light' });
  await openSkills(page);
  await expect(page.getByRole('button', { name: '自定义技能' })).toHaveCount(0);
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.evaluate(() =>
    (window as unknown as { emitLanguage: (language: string) => void }).emitLanguage('en-US'),
  );
  await expect(page.getByRole('button', { name: 'Custom skill' })).toHaveCount(0);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const row = page
    .getByRole('button', { name: 'Find publicly available scores Skill description' })
    .locator('..');
  await row.locator('.skills-example-button').click();
  const demo = page.getByRole('dialog', {
    name: /Example demonstration \(simplified from a real case\)/,
  });
  await expect(demo.getByRole('img', { name: 'Score result' })).toBeVisible();
  const box = await demo.boundingBox();
  expect(box!.width).toBeLessThanOrEqual(860);
  expect(box!.height).toBeLessThanOrEqual(560);
});
