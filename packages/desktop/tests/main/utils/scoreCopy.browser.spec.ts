import { expect, test } from '@playwright/test';

const source = '00000000-0000-4000-8000-000000000001';
const score = {
  documentId: '00000000-0000-4000-8000-000000000002',
  title: '小步舞曲 <Minuet> 🎵',
  createdAt: '2026-01-01T00:00:00Z',
  updatedAt: '2026-01-02T00:00:00Z',
  archivedAt: null,
};

test.use({ userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X) Chrome/130.0.0.0 Safari/537.36' });

test('Chrome on macOS offers a cropped PNG alongside the original score ticket', async ({
  page,
}) => {
  await page.route('**/api/v1/library/instance', (route) =>
    route.fulfill({ json: { instanceId: source } }),
  );
  await page.route('**/api/v1/library/scores?*', (route) =>
    route.fulfill({ json: { items: [score], total: 1, offset: 0, nextOffset: null } }),
  );
  const svg =
    '<svg xmlns="http://www.w3.org/2000/svg" width="300" height="900"><rect width="300" height="300" fill="red"/></svg>';
  await page.route('**/api/v1/library/scores/*/preview', (route) =>
    route.fulfill({
      json: { state: 'ready', dataUrl: 'data:image/svg+xml,' + encodeURIComponent(svg) },
    }),
  );
  await page.route('**/api/v1/library/score-copy', (route) =>
    route.fulfill({ json: { kind: 'waiting' } }),
  );
  await page.goto('/');
  const card = page.locator('.score-card');
  await card.locator('img').evaluate((img: HTMLImageElement) => img.decode());
  for (const layout of ['grid', 'list']) {
    if (layout === 'list') await page.getByRole('button', { name: '列表' }).click();
    const result = await card.evaluate(async (element) => {
      const data = new DataTransfer();
      element.dispatchEvent(new DragEvent('dragstart', { bubbles: true, dataTransfer: data }));
      element.dispatchEvent(new DragEvent('dragend', { bubbles: true, dataTransfer: data }));
      const html = data.getData('text/html');
      const doc = new DOMParser().parseFromString(html, 'text/html');
      const image = new Image();
      image.src =
        doc.querySelector<HTMLElement>('[data-ossia-preview]')?.dataset.ossiaPreview ?? '';
      await image.decode();
      const canvas = document.createElement('canvas');
      const ctx = canvas.getContext('2d')!;
      ctx.drawImage(image, 0, 0);
      return {
        plain: data.getData('text/plain'),
        custom: data.getData('application/x-ossia-score-transfer'),
        png: image.src.startsWith('data:image/png;base64,'),
        size: [image.naturalWidth, image.naturalHeight],
        pixel: Array.from(ctx.getImageData(100, 100, 1, 1).data),
      };
    });
    expect(result.plain).toBe(result.custom);
    expect(result.plain).toContain(source);
    expect(result.png).toBe(true);
    expect(result.size).toEqual([360, 292]);
    expect(result.pixel).toEqual([255, 0, 0, 255]);
  }
});
