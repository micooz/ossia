import { expect, test } from '@playwright/test';

import { firstId, hash, mockScoreRuntime, olderVersionId, versionId } from '../score-runtime.ts';

test('manages historical versions with confirmation and retry', async ({ context, page }) => {
  await mockScoreRuntime(context);
  let attempts = 0;
  await page.route('**/api/v1/documents/*/versions?*', async (route) => {
    if (attempts < 2) return route.fallback();
    await route.fulfill({
      json: {
        items: [
          {
            versionId,
            documentId: firstId,
            seq: 2,
            parentVersionId: null,
            sourceHash: hash,
            origin: 'edit',
            author: 'test',
            summary: '当前版本',
            createdAt: '2026-11-10T00:00:00Z',
          },
        ],
        total: 1,
        offset: 0,
        nextOffset: null,
      },
    });
  });
  await page.route('**/api/v1/documents/*/versions/delete', async (route) => {
    expect(route.request().postDataJSON()).toEqual({ versionIds: [olderVersionId] });
    attempts++;
    if (attempts === 1) {
      await route.fulfill({
        status: 500,
        json: { error: { code: 'storage-error', message: 'failed' } },
      });
    } else {
      await route.fulfill({ json: null });
    }
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.locator('.score-version-control').getByRole('button').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await page.locator('.score-version-control').getByRole('button').click();
  const viewedRow = page.getByRole('menuitemradio', { name: /版本 1/ });
  await viewedRow.hover();
  const rowWidth = await viewedRow.boundingBox();
  const bodyWidth = await viewedRow.locator('.ui-menu-item-body').boundingBox();
  expect(bodyWidth!.width).toBeGreaterThan(rowWidth!.width / 2);
  await expect(page.getByRole('checkbox', { name: '选择删除版本 2' })).toHaveCount(0);
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.getByRole('checkbox', { name: '选择删除版本 1' }).check();
  await page.getByRole('menuitem', { name: '删除所选版本（1）' }).click();
  const confirmation = page.getByRole('dialog', { name: '删除历史版本？' });
  await expect(confirmation).toContainText('无法通过版本历史恢复');
  const cancel = confirmation.getByRole('button', { name: '取消' });
  const borderBefore = await cancel.evaluate((element) => getComputedStyle(element).borderColor);
  const backgroundBefore = await cancel.evaluate(
    (element) => getComputedStyle(element).backgroundColor,
  );
  await cancel.hover();
  await expect(cancel).toHaveCSS('border-color', borderBefore);
  await expect(cancel).not.toHaveCSS('background-color', backgroundBefore);
  await confirmation.getByRole('heading').hover();
  await page.emulateMedia({ colorScheme: 'dark' });
  const darkBorder = await cancel.evaluate((element) => getComputedStyle(element).borderColor);
  const darkBackground = await cancel.evaluate(
    (element) => getComputedStyle(element).backgroundColor,
  );
  await cancel.hover();
  await expect(cancel).toHaveCSS('border-color', darkBorder);
  await expect(cancel).not.toHaveCSS('background-color', darkBackground);
  const confirm = confirmation.getByRole('button', { name: '永久删除' });
  await page.keyboard.press('Tab');
  await expect(confirm).toBeFocused();
  expect(await confirm.evaluate((button) => button.matches(':focus-visible'))).toBe(true);
  await expect(confirm).toHaveCSS('box-shadow', /0px 0px 0px 2px/);
  await confirm.click();
  await expect(confirmation).toBeVisible();
  await expect(confirmation.getByRole('alert')).toHaveText('删除失败，请重试。');
  await confirmation.getByRole('button', { name: '永久删除' }).click();
  await expect(confirmation).toBeHidden();
  expect(attempts).toBe(2);
  await expect(page.locator('.score-version-trigger')).toHaveText('版本 2（当前）');
});

test('selects multiple history versions in the menu', async ({ context, page }) => {
  await mockScoreRuntime(context, { versionCount: 4 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.locator('.score-version-control').getByRole('button').click();
  const row = page.getByRole('menuitemradio', { name: /版本 3/ });
  await row.hover();
  const bounds = (await row.boundingBox())!;
  await page.mouse.click(bounds.x + 8, bounds.y + bounds.height - 3);
  await expect(page.getByRole('checkbox', { name: '选择删除版本 3' })).toBeChecked();
  await expect(page.locator('.score-version-trigger')).toHaveText('版本 4（当前）');
  const second = page.getByRole('menuitemradio', { name: /版本 2/ });
  await second.focus();
  await page.keyboard.press('Space');
  await expect(page.getByRole('checkbox', { name: '选择删除版本 2' })).toBeChecked();
  const action = page.getByRole('menuitem', { name: '删除所选版本（2）' });
  await expect(action).toBeVisible();
  const footer = page.locator('.score-version-menu');
  const menuBox = (await footer.boundingBox())!;
  const actionBox = (await action.boundingBox())!;
  await page.mouse.click(menuBox.x + 10, actionBox.y + actionBox.height / 2);
  await expect(page.getByRole('dialog', { name: '删除历史版本？' })).toBeHidden();
  const normalColor = await action.evaluate((element) => getComputedStyle(element).color);
  await action.hover();
  await expect(action).not.toHaveCSS('color', normalColor);
  await expect(action).toHaveCSS('text-decoration-line', 'none');
  await action.focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: '删除历史版本？' });
  await expect(dialog).toContainText('2 个版本');
  await dialog.getByRole('button', { name: '取消' }).click();
  await expect(page.getByRole('menuitem', { name: '删除所选版本（2）' })).toBeVisible();
});

test('keeps the delete action in place when the version list reaches the bottom', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, { versionCount: 24 });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 23/ }).hover();
  await page.getByRole('checkbox', { name: '选择删除版本 23' }).check();
  const menu = page.locator('.score-version-menu');
  const footer = page.locator('.score-version-delete-footer');
  const measure = () =>
    footer.evaluate((element) => {
      const menuBox = element.closest('.score-version-menu')!.getBoundingClientRect();
      const buttonBox = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      return {
        gap: menuBox.bottom - buttonBox.bottom,
        height: buttonBox.height,
        centerOffset:
          (parseFloat(style.paddingTop) -
            parseFloat(style.paddingBottom) -
            (menuBox.bottom - buttonBox.bottom - 1)) /
          2,
      };
    });
  const before = await measure();
  expect(Math.abs(before.centerOffset)).toBeLessThan(1.25);
  expect(await menu.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true);
  await menu.evaluate((element) => {
    element.scrollTop = (element.scrollHeight - element.clientHeight) / 2;
  });
  const covered = await footer.evaluate((element) => {
    const menuBox = element.closest('.score-version-menu')!.getBoundingClientRect();
    const buttonBox = element.getBoundingClientRect();
    const hit = document.elementFromPoint(buttonBox.left + buttonBox.width / 2, menuBox.bottom - 3);
    return hit === element || element.contains(hit);
  });
  expect(covered).toBe(true);
  await menu.evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  const after = await measure();
  expect(Math.abs(after.gap - before.gap)).toBeLessThan(1);
  expect(after.height).toBeCloseTo(before.height, 1);
  expect(Math.abs(after.centerOffset)).toBeLessThan(1.25);
});

test('other score pages leave a deleted historical version', async ({ context, page }) => {
  const runtime = await mockScoreRuntime(context);
  let deleted = false;
  await context.route('**/api/v1/documents/*/versions?*', async (route) => {
    if (!deleted) return route.fallback();
    await route.fulfill({
      json: {
        items: [
          {
            versionId,
            documentId: firstId,
            seq: 2,
            parentVersionId: null,
            sourceHash: hash,
            origin: 'edit',
            author: 'test',
            summary: '当前版本',
            createdAt: '2026-11-10T00:00:00Z',
          },
        ],
        total: 1,
        offset: 0,
        nextOffset: null,
      },
    });
  });
  await context.route('**/api/v1/documents/*/versions/delete', async (route) => {
    deleted = true;
    runtime.emit('versions-changed', firstId);
    await route.fulfill({ json: null });
  });
  const other = await context.newPage();
  await Promise.all([
    page.goto(`/scores?documentId=${firstId}`),
    other.goto(`/scores?documentId=${firstId}`),
  ]);
  await other.locator('.score-version-trigger').click();
  await other.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(other.locator('.score-version-trigger')).toHaveText('版本 1');
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).hover();
  await page.getByRole('checkbox', { name: '选择删除版本 1' }).check();
  await page.getByRole('menuitem', { name: '删除所选版本（1）' }).click();
  await page
    .getByRole('dialog', { name: '删除历史版本？' })
    .getByRole('button', { name: '永久删除' })
    .click();
  await expect(other.locator('.score-version-trigger')).toHaveText('版本 2（当前）');
  await other.close();
});

test('version selection, restore order and export dialog use the viewed version', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  const versionButton = page.locator('.score-version-control').getByRole('button');
  const versionControl = page.locator('.score-version-control');
  await expect(versionButton).toHaveText('版本 2（当前）');
  await expect(versionButton).toHaveAccessibleName('版本 2（当前）');
  const normalColor = await versionButton.evaluate((node) => getComputedStyle(node).color);
  const brandColor = await page.evaluate(() => {
    const probe = document.createElement('span');
    probe.style.color = 'color-mix(in srgb, var(--accent) 82%, var(--ink))';
    document.body.append(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  });
  await versionButton.click();
  await expect(page.getByRole('menuitemradio', { name: /当前草稿/ })).toHaveCount(0);
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  const restore = page.getByRole('button', { name: '恢复至此版本' });
  await expect(restore).toBeVisible();
  await expect(versionButton).not.toBeFocused();
  expect(await versionButton.evaluate((node) => getComputedStyle(node).outlineStyle)).toBe('none');
  await expect(versionButton).toHaveText('版本 1');
  await expect(versionControl).toHaveAttribute('data-viewing-version', 'true');
  expect(await versionControl.evaluate((node) => getComputedStyle(node).backgroundColor)).not.toBe(
    'rgba(0, 0, 0, 0)',
  );
  expect(await versionButton.evaluate((node) => getComputedStyle(node).color)).toBe(brandColor);
  expect(
    await versionButton
      .locator('.score-selector-chevron')
      .evaluate((node) => getComputedStyle(node).color),
  ).toBe(brandColor);
  expect(
    await versionButton
      .locator('.score-selector-label')
      .evaluate((node) => getComputedStyle(node).color),
  ).toBe(brandColor);
  await expect(page.locator('.score-context-region')).toHaveCount(0);
  await expect(
    page.locator('.topbar-right').getByRole('button', { name: '恢复至此版本' }),
  ).toHaveCount(0);
  await versionButton.click();
  await page.getByRole('menuitemradio', { name: /版本 2/ }).click();
  await expect(restore).toHaveCount(0);
  await expect(versionButton).toHaveText('版本 2（当前）');
  await expect(versionControl).not.toHaveAttribute('data-viewing-version');
  await expect(versionButton).toHaveCSS('color', normalColor);
  await versionButton.click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await expect(dialog.getByRole('heading', { name: '导出', exact: true })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: '导出', exact: true })).toBeFocused();
  expect(
    await dialog
      .getByRole('button', { name: '关闭' })
      .evaluate((node) => getComputedStyle(node).outlineStyle),
  ).toBe('none');
  await expect(dialog.getByRole('navigation', { name: '导出格式' })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: '导出设置' })).toHaveCount(0);
  await expect(dialog.getByRole('heading', { name: '导出预览' })).toHaveCount(0);
  await expect(dialog.locator('.export-dialog-header p')).toHaveCount(0);
  expect(await dialog.locator('.export-format strong').allTextContents()).toEqual([
    'Ossia',
    'PDF',
    'PNG',
    'SVG',
    'MIDI',
    'MusicXML',
    'WAV',
  ]);
  await expect(dialog.getByRole('button', { name: '版本 1' })).toBeVisible();
  await dialog.getByRole('button', { name: /PDF/ }).click();
  await expect(dialog.locator('.export-preview-stage img')).toHaveCount(2);
  expect(h.versionRenders).toEqual([olderVersionId]);
  await expect(dialog.getByText('第 1 页 / 共 2 页')).toBeVisible();
  await expect(dialog.locator('.export-page-count')).toHaveCSS('border-top-width', '0px');
  await dialog.locator('.export-preview-stage').evaluate((stage) => {
    stage.scrollTop = stage.scrollHeight;
  });
  await expect(dialog.getByText('第 2 页 / 共 2 页')).toBeVisible();
  const includeDrawing = dialog.getByRole('checkbox', { name: '包含绘图' });
  await expect(includeDrawing).toBeChecked();
  await expect
    .poll(() =>
      dialog.evaluate((node) => {
        const drawingRow = node.querySelector('label[for="export-include-drawing"]')!;
        const passwordLabel = node.querySelector('label[for="export-pdf-password"]')!;
        return (
          drawingRow.getBoundingClientRect().top - passwordLabel.getBoundingClientRect().bottom
        );
      }),
    )
    .toBeGreaterThanOrEqual(10);
  await includeDrawing.focus();
  await page.keyboard.press('Space');
  await expect(includeDrawing).not.toBeChecked();
  await page.keyboard.press('Space');
  await expect(includeDrawing).toBeChecked();
  const outline = dialog.getByRole('checkbox', { name: '增强字体兼容性', exact: true });
  await expect(outline).not.toBeChecked();
  const help = dialog.getByRole('button', { name: '增强字体兼容性说明' });
  await help.hover();
  await expect(dialog.getByRole('tooltip')).toContainText('文字无法搜索或复制');
  await dialog.getByLabel('文件名').hover();
  await expect(dialog.getByRole('tooltip')).toHaveCount(0);
  await outline.check();
  const password = dialog.getByLabel('PDF 密码');
  expect(await password.evaluate((input: HTMLInputElement) => input.form !== null)).toBe(true);
  await password.fill('secret');
  await dialog.getByRole('button', { name: '显示密码' }).click();
  await expect(password).toHaveAttribute('type', 'text');
  await expect(password).toHaveValue('secret');
  await dialog.getByRole('button', { name: '隐藏密码' }).click();
  await expect(password).toHaveAttribute('type', 'password');
  await dialog.getByRole('checkbox', { name: '导出指定页面' }).check();
  await dialog.getByLabel('起始页').fill('2');
  const pdfDownload = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  const pdf = await pdfDownload;
  expect(new URL(pdf.url()).searchParams.get('filename')).toBe('合成钢琴练习 - v1.pdf');
  expect(pdf.suggestedFilename()).toBe('合成钢琴练习 - v1.pdf');
  expect(h.outputs).toHaveLength(1);
  expect(h.outputs[0]).toMatchObject({
    format: 'pdf',
    pages: [2],
    width: null,
    pdfPassword: 'secret',
    pdfOutline: true,
    pngQuality: null,
    pngTransparent: null,
    source: { kind: 'version', versionId: olderVersionId },
  });
  await dialog.getByRole('checkbox', { name: '导出指定页面' }).uncheck();
  await expect(page.locator('.export-result')).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: /MIDI/ }).click();
  await expect(dialog.locator('.export-preview')).toBeVisible();
  await expect(dialog.locator('.export-preview-stage img')).toHaveCount(2);
  await dialog.getByRole('button', { name: /WAV/ }).click();
  await expect(dialog.locator('.export-preview')).toBeVisible();
  await expect(dialog.locator('.export-preview-stage img')).toHaveCount(2);
  const wavDownload = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await wavDownload).suggestedFilename()).toBe('合成钢琴练习 - v1.wav');
  expect(h.outputs).toHaveLength(2);
  await expect(outline).toBeHidden();
  expect(h.outputs[1]).not.toHaveProperty('pdfOutline');
  expect(h.outputs[1]).toMatchObject({
    format: 'wav',
    pages: null,
    width: null,
    pdfPassword: null,
    pngQuality: null,
    pngTransparent: null,
    source: { kind: 'version', versionId: olderVersionId },
  });
  await dialog.getByRole('button', { name: /PNG/ }).click();
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText('有损压缩图')).toBeVisible();
  await expect(dialog.getByText('无损矢量图')).toBeVisible();
  await dialog.getByLabel('文件名').fill('版本导出');
  await dialog.getByLabel('像素宽度').fill('2400');
  const quality = dialog.getByRole('slider', { name: '图片质量' });
  await quality.focus();
  await page.keyboard.press('Home');
  await expect(quality).toHaveAttribute('aria-valuenow', '30');
  for (let value = 30; value < 72; value++) await page.keyboard.press('ArrowRight');
  await expect(quality).toHaveAttribute('aria-valuenow', '72');
  await expect(dialog.getByText('图片质量 72%')).toBeVisible();
  await dialog.getByLabel('透明背景').check();
  await expect(dialog.getByRole('checkbox', { name: '导出指定页面' })).not.toBeChecked();
  await expect(dialog.locator('.export-preview-stage img')).toHaveCount(2);
  const pngDownload = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await pngDownload).suggestedFilename()).toBe('版本导出.zip');
  expect(h.outputs).toHaveLength(3);
  expect(h.outputs[2]).toMatchObject({
    format: 'png',
    pages: [1, 2],
    width: 2400,
    pdfPassword: null,
    pngQuality: 72,
    pngTransparent: true,
    source: { kind: 'version', versionId: olderVersionId },
  });
  await dialog.getByRole('button', { name: /SVG/ }).click();
  await dialog.getByRole('checkbox', { name: '导出指定页面' }).check();
  await dialog.getByLabel('起始页').fill('2');
  const svgDownload = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await svgDownload).suggestedFilename()).toBe('版本导出.svg');
  expect(h.outputs[3]).toMatchObject({ format: 'svg', pages: [2] });
  await dialog.getByRole('button', { name: /PNG/ }).click();
  const selectedPng = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  expect((await selectedPng).suggestedFilename()).toBe('版本导出.png');
  expect(h.outputs[4]).toMatchObject({ format: 'png', pages: [2] });
  await expect(page.locator('.export-result')).toHaveCount(0);
  await expect(page.getByRole('button', { name: '打开位置' })).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: '关闭' }).click();
  await expect(dialog).not.toBeVisible();
  await expect(page.getByRole('main')).toBeFocused();
  expect(await dialog.evaluate((node) => getComputedStyle(node).flexDirection)).toBe('column');
  await page.getByRole('button', { name: '导出' }).click();
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: /PDF/ }).click();
  await expect(dialog.getByLabel('PDF 密码')).toHaveAttribute('type', 'password');
  await expect(dialog.getByLabel('PDF 密码')).toHaveValue('');
  await dialog.getByRole('button', { name: '关闭' }).click();
  await expect(dialog).not.toBeVisible();
  await page.getByRole('button', { name: '恢复至此版本' }).click();
  await expect(page.getByRole('heading', { name: '恢复至此版本？' })).toBeVisible();
  const confirmDialog = page.getByRole('dialog', { name: '恢复至此版本？' });
  await expect(confirmDialog.locator('.confirm-dialog-footer')).toBeVisible();
  await expect(confirmDialog).toHaveCSS('outline-style', 'none');
  await page.getByRole('button', { name: '确认恢复' }).click();
  await expect.poll(() => h.restores).toHaveLength(1);
  await expect(page.getByRole('main')).toBeFocused();
  expect(h.restores[0]).toMatchObject({
    versionId: olderVersionId,
    expectedSourceHash: h.states[0]!.sourceHash,
    discardCurrentEdit: true,
  });
});
