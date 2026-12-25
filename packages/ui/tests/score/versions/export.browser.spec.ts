import { expect, test, type Page } from '@playwright/test';

import type { ScorePlayback } from '../../../src/generated/protocol.ts';
import { measureSpan, playback as scorePlayback } from '../playback-fixture.ts';
import { doneJob } from '../score-runtime-data.ts';
import { firstId, hash, mockScoreRuntime, secondId } from '../score-runtime.ts';

test('export settings persist per score without saving the PDF password', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByLabel('PDF 密码').fill('secret');
  await dialog.getByRole('button', { name: /PNG/ }).click();
  await dialog.getByLabel('文件名').fill('我的导出');
  await dialog.getByLabel('像素宽度').fill('2400');
  await dialog.getByLabel('透明背景').check();
  await dialog.getByLabel('包含绘画').uncheck();
  const quality = dialog.getByRole('slider', { name: '图片质量' });
  await quality.focus();
  await page.keyboard.press('Home');
  await expect(dialog.getByLabel('导出指定页面')).toBeEnabled();
  await dialog.getByLabel('导出指定页面').check();
  await dialog.getByLabel('起始页').fill('2');
  await dialog.getByRole('button', { name: '关闭' }).click();
  await page.reload();
  await page.getByRole('button', { name: '导出' }).click();
  await expect(dialog.getByRole('button', { name: /PNG/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(dialog.getByLabel('文件名')).toHaveValue('我的导出');
  await expect(dialog.getByLabel('像素宽度')).toHaveValue('2400');
  await expect(dialog.getByLabel('透明背景')).toBeChecked();
  await expect(dialog.getByLabel('包含绘画')).not.toBeChecked();
  await expect(quality).toHaveAttribute('aria-valuenow', '30');
  await expect(dialog.getByLabel('导出指定页面')).toBeChecked();
  await expect(dialog.getByLabel('起始页')).toHaveValue('2');
  await dialog.getByLabel('结束页').fill('3');
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: /PDF/ }).click();
  await expect(dialog.getByLabel('PDF 密码')).toHaveValue('');
  expect(await page.evaluate(() => JSON.stringify(localStorage))).not.toContain('secret');
  await page.goto(`/scores?documentId=${secondId}`);
  await page.getByRole('button', { name: '导出' }).click();
  await expect(dialog.getByRole('button', { name: /PDF/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(dialog.getByLabel('文件名')).not.toHaveValue('我的导出');
});

test('export settings handle invalid or unavailable browser storage', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await page.evaluate((id) => localStorage.setItem(`ossia:export-settings:v1:${id}`, '{'), firstId);
  await page.reload();
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await expect(dialog.getByRole('button', { name: /PDF/ })).toHaveAttribute('aria-pressed', 'true');
  await page.evaluate(() => {
    Storage.prototype.setItem = () => {
      throw new Error('storage unavailable');
    };
  });
  await dialog.getByRole('button', { name: /PNG/ }).click();
  await dialog.getByLabel('像素宽度').fill('1200');
  await expect(dialog.getByLabel('像素宽度')).toHaveValue('1200');
});

test('export preview can recover from a page loading error', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  let fail = true;
  await page.route('**/renders/*/pages/*', async (route) => {
    if (fail) await route.fulfill({ status: 502, body: 'unavailable' });
    else await route.fallback();
  });
  await page.getByRole('button', { name: '导出', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '导出' });
  await expect(dialog.getByRole('alert')).toContainText('无法载入谱面');
  await expect(dialog.locator('.export-page-count')).toHaveCount(0);
  fail = false;
  await dialog.getByRole('button', { name: '重试' }).click();
  await expect(dialog.locator('.export-preview-stage img')).toHaveCount(2);
  await expect(dialog.getByText('第 1 页 / 共 2 页')).toBeVisible();
});

test('whole MIDI export defaults to repeats and remembers the original MIDI option', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  const dialog = page.locator('.export-dialog');
  await page.getByRole('button', { name: '导出' }).click();
  await dialog.getByRole('button', { name: /MIDI/ }).click();
  const option = dialog.getByLabel('展开反复记号');
  await expect(option).toBeChecked();
  await expect(dialog.getByText(/按演奏顺序导出/)).toHaveCount(0);
  const help = dialog.getByRole('button', { name: '反复记号导出说明' });
  await help.hover();
  await expect(help).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await expect(dialog.getByRole('tooltip')).toContainText('按演奏顺序导出');
  await dialog.getByLabel('文件名').hover();
  await expect(dialog.getByRole('tooltip')).toHaveCount(0);
  await help.focus();
  await expect(dialog.getByRole('tooltip')).toContainText('按演奏顺序导出');
  await help.click();
  await expect(option).toBeChecked();
  expect(h.outputs).toHaveLength(0);
  for (const expandRepeats of [true, false]) {
    if (!expandRepeats) await option.uncheck();
    const download = page.waitForEvent('download');
    await dialog.getByRole('button', { name: '导出', exact: true }).click();
    await download;
    expect(h.outputs.at(-1)).toMatchObject({ format: 'midi', expandRepeats, audioRange: null });
  }
  await page.reload();
  await page.getByRole('button', { name: '导出' }).click();
  await expect(option).not.toBeChecked();
  await dialog.getByRole('button', { name: /WAV/ }).click();
  await expect(option).toHaveCount(0);
});

test('MIDI and WAV exports accept validated measure ranges', async ({ context, page }) => {
  const playback: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 6,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 1,
      },
    ],
    groups: [],
    systems: [
      {
        page: 1,
        systemIndex: 0,
        measureStart: 1,
        measureEnd: 3,
        startSeconds: 0,
        endSeconds: 6,
        x0: 10,
        x1: 90,
        y0: 18,
        y1: 32,
      },
    ],
  };
  const h = await mockScoreRuntime(context, { playback });
  await page.goto(`/scores?documentId=${firstId}`);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /MIDI/ }).click();
  const range = dialog.getByLabel('导出指定小节');
  await expect(range).toBeEnabled();
  const label = dialog.getByText('展开反复记号');
  const enabledColor = await label.evaluate((el) => getComputedStyle(el).color);
  await range.check();
  await expect(label).not.toHaveCSS('color', enabledColor);
  await expect(dialog.getByLabel('展开反复记号')).toBeDisabled();
  const help = dialog.getByRole('button', { name: '反复记号导出说明' });
  await help.hover();
  await expect(dialog.getByRole('tooltip')).toContainText('按原始 MIDI 截取');
  await dialog.getByLabel('起始小节').fill('2');
  await dialog.getByLabel('结束小节').fill('3');

  const midiDownload = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  await midiDownload;
  expect(h.outputs[0]).toMatchObject({
    format: 'midi',
    audioRange: { start: 2, end: 3 },
  });

  expect(h.outputs[0]).not.toHaveProperty('expandRepeats');
  await range.uncheck();
  await expect(dialog.getByLabel('展开反复记号')).toBeChecked();
  await range.check();
  await dialog.getByLabel('起始小节').fill('2');
  await dialog.getByLabel('结束小节').fill('4');
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeDisabled();
  await dialog.getByLabel('结束小节').fill('3');

  await dialog.getByRole('button', { name: /WAV/ }).click();
  await expect(range).toBeEnabled();
  await expect(range).toBeChecked();
  const wavDownload = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  await wavDownload;
  expect(h.outputs[1]).toMatchObject({
    format: 'wav',
    audioRange: { start: 2, end: 3 },
  });
  await dialog.getByRole('button', { name: /PDF/ }).click();
  const pdfDownload = page.waitForEvent('download');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  await pdfDownload;
  expect(h.outputs[2]).toMatchObject({ format: 'pdf', audioRange: null });
  await dialog.getByRole('button', { name: /WAV/ }).click();
  await expect(range).toBeChecked();
  await page.reload();
  await page.getByRole('button', { name: '导出' }).click();
  await expect(range).toBeChecked();
  await expect(dialog.getByLabel('起始小节')).toHaveValue('2');
  await expect(dialog.getByLabel('结束小节')).toHaveValue('3');
  await dialog.getByLabel('结束小节').fill('4');
  await page.reload();
  await page.getByRole('button', { name: '导出' }).click();
  await expect(dialog.getByLabel('结束小节')).toHaveValue('4');
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeDisabled();
  await dialog.getByLabel('结束小节').fill('3');
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeEnabled();
});

test('export displays actual stage progress and clears it on failure', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  let phase: 'queued' | 'pages' | 'audio' | 'error' = 'queued';
  const job = {
    jobId: 'progress-job',
    documentId: firstId,
    kind: 'output',
    state: 'queued',
    sourceHash: hash,
    phase: 'queued',
    result: null,
    error: null,
  };
  await context.route('**/api/v1/outputs', (route) => route.fulfill({ json: job }));
  await context.route('**/api/v1/jobs/progress-job', (route) => {
    const current =
      phase === 'error'
        ? {
            ...job,
            state: 'error',
            error: { code: 'storage-error', message: 'export failed', detail: null },
          }
        : { ...job, state: phase === 'queued' ? 'queued' : 'running', phase: 'execute' };
    const progress =
      phase === 'pages'
        ? { phase: 'pages', completed: 1, total: 2 }
        : phase === 'audio'
          ? { phase: 'audio', completed: 40, total: 100 }
          : null;
    return route.fulfill({ json: { job: current, progress, analysis: null } });
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await page.getByRole('button', { name: '导出', exact: true }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: '导出', exact: true }).click();
  await expect(dialog.getByRole('progressbar', { name: '等待导出' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveJSProperty('open', true);
  phase = 'pages';
  await expect(dialog.getByText('生成页面', { exact: true })).toBeVisible();
  await expect(dialog.getByText('1 / 2', { exact: true })).toBeVisible();
  await expect(dialog.getByRole('progressbar', { name: '生成页面' })).toHaveAttribute('value', '1');
  phase = 'audio';
  await expect(dialog.getByText('渲染音频', { exact: true })).toBeVisible();
  await expect(dialog.getByText('40%', { exact: true })).toBeVisible();
  phase = 'error';
  await expect(dialog.getByRole('progressbar')).toHaveCount(0);
  await expect(dialog.getByText('export failed')).toBeVisible();
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeEnabled();
});

async function holdVersionRender(page: Page) {
  let release!: () => void;
  const pending = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route('**/versions/*/render', async (route) => {
    await pending;
    await route.fallback();
  });
  return release;
}

test('measure availability waits for the version preview', async ({ context, page }) => {
  await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(2);
  const release = await holdVersionRender(page);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /MIDI/ }).click();
  const hint = dialog.getByText('当前版本没有可识别的小节范围');
  const range = dialog.getByLabel('导出指定小节');
  try {
    await expect(dialog.locator('.score-loading')).toBeVisible();
    await expect(range).toBeDisabled();
    expect(await hint.count()).toBe(0);
  } finally {
    release();
  }
  await expect(range).toBeEnabled();
  await expect(hint).toHaveCount(0);
});

test('WAV shows the unavailable hint after an empty measure result', async ({ context, page }) => {
  await mockScoreRuntime(context, {
    playback: {
      renderKey: hash,
      sourceHash: hash,
      durationSeconds: 2,
      parts: [],
      groups: [],
      systems: [],
      notes: [],
    },
  });
  await page.goto('/scores?documentId=' + firstId);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /WAV/ }).click();
  await expect(dialog.getByText('当前版本没有可识别的小节范围')).toBeVisible();
  await expect(dialog.getByLabel('导出指定小节')).toBeDisabled();
});

test('pending export previews do not report missing pages or invalidate saved page ranges', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.evaluate(
    (id) =>
      localStorage.setItem(
        'ossia:export-settings:v1:' + id,
        JSON.stringify({ format: 'png', pageRangeEnabled: true, pageStart: 1, pageEnd: 2 }),
      ),
    firstId,
  );
  await page.reload();
  await expect(page.locator('.score-image')).toHaveCount(2);
  const release = await holdVersionRender(page);
  const dialog = page.locator('.export-dialog');
  await dialog.evaluate((el) => {
    const stage = el.querySelector('.export-preview-stage')!;
    const observer = new MutationObserver((records) => {
      if (
        records.some((r) => Array.from(r.addedNodes).some((n) => n.textContent === '尚无可用谱面'))
      )
        el.setAttribute('data-empty-preview', 'true');
    });
    observer.observe(stage, { childList: true, subtree: true });
  });
  await page.getByRole('button', { name: '导出' }).click();
  try {
    for (const format of ['PNG', 'PDF', 'SVG', 'MusicXML']) {
      await dialog.getByRole('button', { name: new RegExp(format) }).click();
      await expect(dialog.locator('.score-loading')).toBeVisible();
      if (format === 'MusicXML') continue;
      await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeDisabled();
      await expect(dialog.locator('input:invalid')).toHaveCount(0);
      await expect(dialog.getByLabel('起始页')).toBeDisabled();
    }
  } finally {
    release();
  }
  await expect(dialog.locator('.export-preview-stage img')).toHaveCount(2);
  await dialog.getByRole('button', { name: /PNG/ }).click();
  await expect(dialog.getByLabel('结束页')).toHaveValue('2');
  await expect(dialog.getByLabel('结束页')).toBeEnabled();
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeEnabled();
  await expect(dialog).not.toHaveAttribute('data-empty-preview', 'true');
});

test('saved measures wait for playback data and survive a failed request', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context, {
    playback: scorePlayback([measureSpan(1, 0, 1, 10, 40), measureSpan(2, 1, 2, 40, 80)]),
  });
  await page.addInitScript(
    (id) =>
      localStorage.setItem(
        'ossia:export-settings:v1:' + id,
        JSON.stringify({
          format: 'midi',
          measureRangeEnabled: true,
          measureStart: 2,
          measureEnd: 2,
        }),
      ),
    firstId,
  );
  let fail = true;
  await page.route('**/renders/*/playback', async (route) => {
    if (fail) await route.fulfill({ status: 502, body: 'unavailable' });
    else await route.fallback();
  });
  await page.goto('/scores?documentId=' + firstId);
  await expect(page.locator('.score-image')).toHaveCount(2);
  const release = await holdVersionRender(page);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  try {
    await expect(dialog.locator('.score-loading')).toBeVisible();
    await expect(dialog.getByLabel('导出指定小节')).toBeChecked();
    await expect(dialog.getByLabel('起始小节')).toHaveCount(0);
    await expect(dialog.getByLabel('结束小节')).toHaveCount(0);
  } finally {
    release();
  }
  await expect(dialog.locator('.export-preview-stage img')).toHaveCount(2);
  await expect(dialog.getByText('当前版本没有可识别的小节范围')).toHaveCount(0);
  await expect(dialog.getByText('无法载入小节范围')).toBeVisible();
  await expect(dialog.getByLabel('起始小节')).toHaveCount(0);
  await expect(dialog.getByLabel('结束小节')).toHaveCount(0);
  await expect(dialog.getByLabel('导出指定小节')).toBeChecked();
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeDisabled();
  await expect(dialog.getByLabel('导出指定小节')).toBeEnabled();
  fail = false;
  await dialog.getByRole('button', { name: '重试' }).click();
  await expect(dialog.getByLabel('结束小节')).toBeEnabled();
  await expect(dialog.getByLabel('起始小节')).toHaveValue('2');
  await expect(dialog.getByLabel('结束小节')).toHaveValue('2');
  await expect(dialog.getByRole('button', { name: '导出', exact: true })).toBeEnabled();
});

test('MusicXML automatically skips unpaired slurs without affecting MIDI', async ({
  context,
  page,
}) => {
  const h = await mockScoreRuntime(context);
  await page.goto('/scores?documentId=' + firstId);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /MusicXML/ }).click();
  await expect(dialog.getByRole('checkbox')).toHaveCount(0);
  for (const format of ['musicxml', 'midi']) {
    if (format === 'midi') await dialog.getByRole('button', { name: /MIDI/ }).click();
    const download = page.waitForEvent('download');
    await dialog.getByRole('button', { name: '导出', exact: true }).click();
    await download;
    expect(h.outputs.at(-1)?.format).toBe(format);
    if (format === 'musicxml') expect(h.outputs.at(-1)?.omitUnpairedSlurs).toBe(true);
    else expect(h.outputs.at(-1)).not.toHaveProperty('omitUnpairedSlurs');
  }
});

test('MusicXML reports conversion warnings and clears them after a clean export', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  let diagnostics = [
    {
      severity: 'warning',
      kind: 'slur',
      message: 'Omitted an unclosed slur (voice 3, line 2, column 4)',
      position: null,
      rawPosition: null,
    },
  ];
  diagnostics.push({
    ...diagnostics[0]!,
    message: 'Omitted a slur without a note anchor (voice 3, tick 8)',
  });
  diagnostics.push({
    ...diagnostics[0]!,
    kind: 'terminal-grace',
    message: 'Kept terminal grace notes without a following attack (voice 3, tick 8)',
  });
  await context.route('**/api/v1/outputs', (route) =>
    route.fulfill({ json: doneJob('output-test', { format: 'musicxml', diagnostics }) }),
  );
  await page.goto('/scores?documentId=' + firstId);
  await page.getByRole('button', { name: '导出' }).click();
  const dialog = page.locator('.export-dialog');
  await dialog.getByRole('button', { name: /MusicXML/ }).click();
  const download = async () => {
    const pending = page.waitForEvent('download');
    await dialog.getByRole('button', { name: '导出', exact: true }).click();
    await pending;
  };
  await download();
  await expect(dialog.getByText(/已导出/)).toBeVisible();
  await expect(dialog.getByText(/连奏线不完整/)).toBeVisible();
  await expect(dialog.getByText(/line 2, column 4/)).not.toBeVisible();
  await expect(dialog.getByText(/已保留乐句末尾的倚音/)).toBeVisible();
  await expect(dialog.getByText(/tick 8/).first()).not.toBeVisible();
  await dialog.getByText('技术详情（3）').click();
  await expect(dialog.getByText(/line 2, column 4/)).toBeVisible();
  diagnostics = [];
  await download();
  await expect(dialog.getByText(/line 2, column 4/)).toHaveCount(0);
  await expect(dialog.getByText('技术详情')).toHaveCount(0);
  await expect(dialog.getByText(/连奏线不完整/)).toHaveCount(0);
});
