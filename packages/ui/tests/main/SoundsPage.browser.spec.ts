import { readFileSync } from 'node:fs';

import { expect, test } from '@playwright/test';

import { mockManagement } from './management.ts';

test('sounds support preview, cancellation, offline re-enable and confirmed deletion', async ({
  page,
}, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  const catalog = JSON.parse(
    readFileSync(new URL('../../../../resources/audio/manifest.json', import.meta.url), 'utf8'),
  );
  const releases = JSON.parse(
    readFileSync(new URL('../../../../scripts/audio/sounds.json', import.meta.url), 'utf8'),
  );
  await page.evaluate(
    ({ banks, packs }) => {
      const bridge = Reflect.get(window, '__TAURI_INTERNALS__');
      const original = bridge.invoke;
      let installed = false;
      let downloading = false;
      let enabled = false;
      let cancelled = false;
      bridge.invoke = async (command: string, args: Record<string, string>) => {
        if (command === 'management_sounds')
          return Object.keys(banks)
            .reverse()
            .map((instrument) => {
              const bank = banks[instrument];
              const pack = packs.findLast((entry: { id: string }) => entry.id === instrument);
              const guitar = instrument === 'guitar';
              const violin = instrument === 'violin';
              return {
                instrument,
                installed: instrument === 'piano' || (guitar && installed) || violin,
                enabled: instrument === 'piano' || (guitar && enabled),
                downloadBytes: pack?.size ?? 0,
                installedBytes: pack?.unpacked ?? 0,
                downloading: (guitar && downloading) || (installed && instrument === 'drums'),
                updateAvailable: violin,
                progress: guitar ? 42 : 65,
                sources: bank.sources ?? [bank],
              };
            });
        if (command === 'management_sound_change') {
          if (args.action === 'enable') {
            if (!installed && !cancelled) downloading = true;
            else installed = enabled = true;
          } else if (args.action === 'cancel') {
            cancelled = true;
            downloading = false;
          } else if (args.action === 'disable') enabled = false;
          else if (args.action === 'delete') enabled = installed = false;
          return;
        }
        if (command === 'management_sound_preview') {
          const bytes = new ArrayBuffer(80044);
          const view = new DataView(bytes);
          for (const [i, name] of [
            [0, 'RIFF'],
            [8, 'WAVEfmt '],
            [36, 'data'],
          ] as const)
            new Uint8Array(bytes, i, name.length).set(new TextEncoder().encode(name));
          for (const [i, value] of [
            [4, 80036],
            [16, 16],
            [24, 8000],
            [28, 16000],
            [40, 80000],
          ] as const)
            view.setUint32(i, value, true);
          for (const [i, value] of [
            [20, 1],
            [22, 1],
            [32, 2],
            [34, 16],
          ] as const)
            view.setUint16(i, value, true);
          return bytes;
        }
        return original(command, args);
      };
    },
    { banks: catalog.instruments, packs: releases },
  );
  await page.getByRole('button', { name: '音色', exact: true }).click();
  const panel = page.getByRole('region', { name: '音色', exact: true });
  const groups = {
    内置: ['钢琴'],
    打击乐: ['架子鼓', '颤音琴', '定音鼓', '钟琴', '马林巴琴', '管钟', '木琴'],
    弦乐: ['弦乐合奏', '低音提琴', '小提琴', '大提琴', '中提琴'],
    拨弦乐: ['吉他', '竖琴', '尤克里里'],
    木管乐: ['长笛', '双簧管', '单簧管', '短笛', '巴松管'],
    铜管乐: ['小号', '圆号', '长号', '大号'],
    键盘乐: ['钢片琴'],
    传统乐器: ['二胡', '古筝'],
  };
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText(Object.keys(groups));
  await expect(panel.getByRole('switch')).toHaveCount(Object.keys(catalog.instruments).length);
  for (const [name, instruments] of Object.entries(groups)) {
    const section = panel.getByRole('region', { name, exact: true });
    await expect(section.getByRole('switch')).toHaveCount(instruments.length);
    for (const [index, instrument] of instruments.entries()) {
      await expect(section.getByRole('switch').nth(index)).toHaveAccessibleName(
        `启用${instrument}音色`,
      );
    }
  }
  const drums = panel.getByRole('switch', { name: '启用架子鼓音色' }).locator('xpath=../..');
  await expect(drums).not.toContainText('Ossia Acoustic Drums');
  for (const { name, source, license, licenseUrl } of catalog.instruments.drums.sources) {
    await expect(drums.getByRole('link', { name: `来源 ${name}`, exact: true })).toHaveAttribute(
      'href',
      source,
    );
    await expect(
      drums.getByRole('link', { name: `${name} ${license}`, exact: true }),
    ).toHaveAttribute('href', licenseUrl);
  }
  await drums.screenshot({ path: testInfo.outputPath('drum-sources.png'), animations: 'disabled' });
  const toggle = page.getByRole('switch', { name: '启用吉他音色' });
  const preview = page.getByRole('button', { name: '试听 吉他' });
  await expect(page.getByRole('switch', { name: '启用钢琴音色' })).toBeDisabled();
  for (const label of ['长笛', '大提琴']) {
    await expect(page.getByRole('switch', { name: `启用${label}音色` })).not.toBeChecked();
    await expect(page.getByRole('button', { name: `试听 ${label}` })).toBeDisabled();
  }
  await expect(preview).toBeDisabled();
  await toggle.click();
  await expect(toggle).toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…42%' })).toHaveAttribute(
    'aria-valuenow',
    '42',
  );
  await expect(page.getByRole('button', { name: '取消', exact: true })).toHaveCount(0);
  await toggle.click();
  await expect(toggle).not.toBeChecked();
  await toggle.click();
  await expect(toggle).toBeChecked();
  await toggle.click();
  await expect(toggle).not.toBeChecked();
  await expect(preview).toBeEnabled();
  const row = toggle.locator('xpath=../..');
  await expect(row).toContainText('来源：Meta Nylon Guitar');
  await expect(row).toContainText(/音色大小：.+ · 已下载/);
  await expect(row).toContainText('许可：CC0');
  await expect(preview).toHaveText('');
  await expect(preview.locator('svg')).toBeVisible();
  await expect(preview.locator('svg')).toHaveAttribute('fill', 'none');
  await preview.click();
  const stop = page.getByRole('button', { name: '停止 吉他' });
  await expect(stop).toHaveText('');
  await expect(stop.locator('svg')).toBeVisible();
  await expect(stop.locator('svg')).toHaveAttribute('fill', 'currentColor');
  await row.screenshot({
    path: testInfo.outputPath('sound-preview-active.png'),
    animations: 'disabled',
  });
  await stop.click();
  await toggle.click();
  await expect(toggle).toBeChecked();
  await page.setViewportSize({ width: 960, height: 700 });
  await expect(page.getByRole('switch', { name: '启用架子鼓音色' })).toBeChecked();
  await page.screenshot({ path: testInfo.outputPath('sounds.png'), animations: 'disabled' });
  await page.getByRole('button', { name: '删除 吉他', exact: true }).click();
  await page.getByRole('heading', { name: '音色', exact: true }).first().click();
  await expect(preview).toBeEnabled();
  await page.getByRole('button', { name: '删除 吉他', exact: true }).click();
  await page.getByRole('button', { name: '确认删除 吉他' }).click();
  await expect(preview).toBeDisabled();
});

test('sound updates preserve the old bank and its switch across cancellation, failure and retry', async ({
  page,
}, testInfo) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    const bridge = Reflect.get(window, '__TAURI_INTERNALS__');
    const original = bridge.invoke;
    const sound = {
      instrument: 'violin',
      installed: true,
      enabled: true,
      updateAvailable: true,
      downloading: false,
      progress: 40,
      downloadBytes: 7823564,
      installedBytes: 8131148,
      sources: [
        {
          name: 'FluidR3 GM Violin (MIDI.js Soundfonts)',
          source: 'https://example.org',
          license: 'CC BY 3.0',
          licenseUrl: 'https://example.org/license',
        },
      ],
      error: '',
    };
    bridge.invoke = async (command: string, args: Record<string, string>) => {
      if (command === 'management_sounds') return [{ ...sound }];
      if (command === 'management_sound_change') {
        sound.error = '';
        if (args.action === 'cancel') sound.downloading = false;
        else if (args.action === 'update') sound.downloading = true;
        else if (args.action === 'disable') sound.enabled = false;
        else throw new Error('unexpected action ' + args.action);
        return;
      }
      return original(command, args);
    };
    Reflect.set(window, 'finishUpdate', (success: boolean) => {
      sound.downloading = false;
      sound.error = success ? '' : 'network failed';
      sound.updateAvailable = !success;
    });
  });
  await page.getByRole('button', { name: '音色', exact: true }).click();
  await expect(
    page.getByRole('region', { name: '音色', exact: true }).getByRole('heading', { level: 2 }),
  ).toHaveText(['弦乐']);
  const toggle = page.getByRole('switch', { name: '启用小提琴音色' });
  const update = page.getByRole('button', { name: '更新 小提琴', exact: true });
  const row = toggle.locator('xpath=../..');
  await expect(row).toContainText('已下载 · 可更新');
  await update.click();
  await expect(row.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(toggle).toBeChecked();
  await expect(row.getByRole('button', { name: '删除 小提琴' })).toBeDisabled();
  await row.getByRole('button', { name: '取消更新 小提琴' }).click();
  await expect(toggle).toBeChecked();
  await update.click();
  await page.evaluate(() => Reflect.get(window, 'finishUpdate')(false));
  await expect(page.locator('.toast-region').getByRole('alert')).toContainText('network failed');
  await expect(row.getByRole('alert')).toHaveCount(0);
  await expect(row.getByRole('button', { name: '试听 小提琴' })).toBeEnabled();
  await expect(toggle).toBeChecked();
  await toggle.click();
  await update.click();
  await expect(toggle).not.toBeChecked();
  await page.setViewportSize({ width: 780, height: 620 });
  await page.screenshot({ path: testInfo.outputPath('sound-update.png') });
  await page.evaluate(() => Reflect.get(window, 'finishUpdate')(true));
  await expect(row.getByRole('progressbar')).toHaveCount(0);
  await expect(update).toHaveCount(0);
  await expect(toggle).not.toBeChecked();
});

test('failed first download resets its switch and retries without showing a delete action', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    const bridge = Reflect.get(window, '__TAURI_INTERNALS__');
    const original = bridge.invoke;
    let attempts = 0;
    bridge.invoke = async (command: string, args: Record<string, string>) => {
      if (command === 'management_sounds')
        return [
          {
            instrument: 'ukulele',
            installed: false,
            enabled: false,
            downloading: attempts === 2,
            progress: 30,
            sources: [
              {
                name: 'FreePats Ukulele',
                source: 'https://example.org',
                license: 'CC0',
                licenseUrl: 'https://example.org/license',
              },
            ],
            downloadBytes: 611005,
            error: attempts === 1 ? 'Download failed' : null,
          },
        ];
      if (command === 'management_sound_change' && args.action === 'enable') {
        attempts++;
        return;
      }
      return original(command, args);
    };
  });
  await page.getByRole('button', { name: '音色', exact: true }).click();
  const toggle = page.getByRole('switch', { name: '启用尤克里里音色' });
  await toggle.click();
  await expect(page.locator('.toast-region').getByRole('alert')).toContainText('Download failed');
  await expect(toggle).not.toBeChecked();
  await expect(page.getByRole('button', { name: '删除 尤克里里' })).toHaveCount(0);
  await page.getByRole('button', { name: '重试下载' }).click();
  await expect(toggle).toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '30');
});

test('category navigation sticks, scrolls to instrument families and tracks page scroll', async ({
  page,
}) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await mockManagement(page);
  await page.goto('/main.html');
  const catalog = JSON.parse(
    readFileSync(new URL('../../../../resources/audio/manifest.json', import.meta.url), 'utf8'),
  );
  const releases = JSON.parse(
    readFileSync(new URL('../../../../scripts/audio/sounds.json', import.meta.url), 'utf8'),
  );
  await page.evaluate(
    ({ banks, packs }) => {
      const bridge = Reflect.get(window, '__TAURI_INTERNALS__');
      const original = bridge.invoke;
      bridge.invoke = async (command: string, args: Record<string, string>) => {
        if (command === 'management_sounds')
          return Object.keys(banks).map((instrument) => {
            const bank = banks[instrument];
            const pack = packs.findLast((entry: { id: string }) => entry.id === instrument);
            return {
              instrument,
              installed: instrument === 'piano',
              enabled: instrument === 'piano',
              downloadBytes: pack?.size ?? 0,
              installedBytes: pack?.unpacked ?? 0,
              downloading: false,
              updateAvailable: false,
              progress: 0,
              sources: bank.sources ?? [bank],
            };
          });
        return original(command, args);
      };
    },
    { banks: catalog.instruments, packs: releases },
  );
  await page.getByRole('button', { name: '音色', exact: true }).click();
  const container = page.locator('.page-content');
  const toolbar = page.locator('.sounds-toolbar');
  const nav = page.locator('.sounds-categories');
  const firstTab = nav.getByRole('button', { name: '内置', exact: true });
  const traditionalTab = nav.getByRole('button', { name: '传统乐器', exact: true });
  const woodwindsTab = nav.getByRole('button', { name: '木管乐', exact: true });
  await expect(firstTab).toHaveAttribute('aria-current', 'location');

  await container.evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect(traditionalTab).toHaveAttribute('aria-current', 'location');

  await container.evaluate((element) => {
    element.scrollTop = 0;
  });
  await expect(firstTab).toHaveAttribute('aria-current', 'location');

  await woodwindsTab.click();
  await expect(woodwindsTab).toHaveAttribute('aria-current', 'location');
  const [box, bar, woodwindsHeading] = await Promise.all([
    container.boundingBox(),
    toolbar.boundingBox(),
    page.getByRole('heading', { name: '木管乐', exact: true }).boundingBox(),
  ]);
  expect(Math.abs(bar!.y - box!.y)).toBeLessThan(2);
  expect(woodwindsHeading!.y).toBeGreaterThanOrEqual(bar!.y + bar!.height - 4);
  expect(woodwindsHeading!.y).toBeLessThan(bar!.y + bar!.height + 80);
});
