import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

for (const initialRuntime of [true, false]) {
  test(`management rejects image and link navigation with runtime ${initialRuntime ? 'on' : 'off'}`, async ({
    page,
  }) => {
    await mockManagement(page, { initialRuntime });
    await page.goto('/main.html');
    const nav = page.getByRole('button', { name: '我的乐谱', exact: true });
    await expect(nav).toBeVisible();
    const results = await nav.evaluate((element) => {
      const image = new DataTransfer();
      const url = 'data:image/svg+xml,%3Csvg%2F%3E';
      image.setData('text/plain', url);
      image.setData('text/uri-list', url);
      image.setData('text/html', `<img src="${url}">`);
      const file = new DataTransfer();
      file.items.add(new File(['<svg/>'], 'preview.svg', { type: 'image/svg+xml' }));
      const link = new DataTransfer();
      link.setData('text/uri-list', 'https://example.org/');
      return [image, file, link].map((dataTransfer) =>
        ['dragenter', 'dragover', 'drop'].map((type) => {
          const event = new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer });
          element.dispatchEvent(event);
          return [event.defaultPrevented, dataTransfer.dropEffect];
        }),
      );
    });
    for (const events of results) {
      for (const event of events) expect(event).toEqual([true, 'none']);
    }
    const commands = await page.evaluate(
      () => (window as Window & { managementCommands?: string[] }).managementCommands,
    );
    expect(commands).not.toContain('management_score_copy');
    await expect(nav).toBeVisible();
  });
}

test('plain text stays editable and a score ticket with an HTML preview still copies', async ({
  page,
}) => {
  await page.route('**/api/v1/library/instance', (route) =>
    route.fulfill({ json: { instanceId: 'target' } }),
  );
  await page.route('**/api/v1/library/scores?*', (route) =>
    route.fulfill({ json: { items: [], total: 0, offset: 0, nextOffset: null } }),
  );
  await page.route('**/api/v1/library/score-copy', (route) =>
    route.fulfill({ json: { kind: 'copied', documentId: 'new', title: 'Minuet' } }),
  );
  await page.goto('/');
  await expect(page.getByText('还没有乐谱')).toBeVisible();
  const input = page.getByPlaceholder('搜索乐谱');
  const text = await input.evaluate((element) => {
    const dataTransfer = new DataTransfer();
    dataTransfer.setData('text/plain', 'Minuet');
    return ['dragover', 'drop'].map((type) =>
      element.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer })),
    );
  });
  expect(text).toEqual([true, true]);
  const transfer = await page.evaluateHandle(() => {
    const dataTransfer = new DataTransfer();
    const offer = {
      source: '00000000-0000-4000-8000-000000000001',
      ticket: '00000000-0000-4000-8000-000000000002',
      origin: 'http://192.168.1.20:3211',
    };
    dataTransfer.setData('text/plain', 'ossia-score-v2 ' + JSON.stringify(offer));
    dataTransfer.setData('text/html', '<span data-ossia-preview=""></span>');
    document.body.dispatchEvent(
      new DragEvent('dragover', { bubbles: true, cancelable: true, dataTransfer }),
    );
    return dataTransfer;
  });
  await expect(page.locator('.score-copy-drop')).toBeVisible();
  await page.locator('.score-copy-drop').dispatchEvent('drop', { dataTransfer: transfer });
  await expect(page.getByText('已复制《Minuet》')).toBeVisible();
});

test('a remote offer waits for approval and a denial cannot publish a copy', async ({ page }) => {
  const target = '00000000-0000-4000-8000-000000000008';
  const offer = {
    source: '00000000-0000-4000-8000-000000000001',
    ticket: '00000000-0000-4000-8000-000000000002',
    origin: 'https://192.168.1.20:3211',
    ca: '-----BEGIN CERTIFICATE-----\nfixture\n-----END CERTIFICATE-----',
  };
  await page.route('**/api/v1/library/instance', (route) =>
    route.fulfill({ json: { instanceId: target } }),
  );
  await page.route('**/api/v1/library/scores?*', (route) =>
    route.fulfill({ json: { items: [], total: 0, offset: 0, nextOffset: null } }),
  );
  const calls: string[] = [];
  let denied = false;
  const claims = new Set<string>();
  await page.route('**/api/v1/library/score-copy', async (route) => {
    const data = route.request().postDataJSON();
    calls.push(data.kind);
    if (data.kind === 'cancel') return route.fulfill({ json: { kind: 'ready' } });
    expect(data.request).toMatchObject({ offer, target, offset: 0 });
    claims.add(data.request.claim);
    return denied
      ? route.fulfill({
          status: 403,
          json: { error: { code: 'forbidden', message: 'score-copy-denied' } },
        })
      : route.fulfill({ json: { kind: 'waiting' } });
  });
  await page.goto('/');
  await expect(page.getByText('还没有乐谱')).toBeVisible();
  await page.evaluate((value) => {
    const dataTransfer = new DataTransfer();
    dataTransfer.setData('text/plain', 'ossia-score-v2 ' + JSON.stringify(value));
    document.body.dispatchEvent(
      new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer }),
    );
  }, offer);
  await expect(page.getByText('正在等待来源电脑允许本次复制…')).toBeVisible();
  denied = true;
  await expect(page.getByText('来源电脑拒绝了本次复制。')).toBeVisible();
  await expect.poll(() => calls.at(-1)).toBe('cancel');
  expect(claims.size).toBe(1);
  expect(calls.slice(0, -1).every((kind) => kind === 'receive')).toBe(true);
  await expect(page.locator('.score-card')).toHaveCount(0);
});
