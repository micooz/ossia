import { expect, test } from '@playwright/test';

import {
  element,
  clickScore,
  scorePoint,
  dragScore,
  enableAnnotations,
  submitText,
} from './annotation-fixture.ts';
import { firstId, mockScoreRuntime } from './score-runtime.ts';

const modifier = process.platform === 'darwin' ? 'Meta' : 'Control';

test('@platform-keyboard modifier-drag accumulates separate marquee regions into one draft group', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context, {
    elementsByPage: {
      1: [element('first-note', 'NoteHead', 30, 24), element('second-note', 'NoteHead', 60, 24)],
    },
  });
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  await page.keyboard.down(modifier);
  await dragScore(page, await scorePoint(page, 0, 0.05, 10), await scorePoint(page, 0, 0.4, 30));
  await expect(page.locator('.score-annotation-pin.is-draft')).toHaveCount(1);
  await expect(page.locator('.score-annotation-box.is-draft')).toHaveCount(1);
  await expect(page.getByRole('textbox', { name: '标注' })).toHaveCount(0);
  await dragScore(page, await scorePoint(page, 0, 0.5, 10), await scorePoint(page, 0, 0.7, 30));
  await expect(page.locator('.score-annotation-pin.is-draft')).toHaveCount(2);
  await expect(page.locator('.score-annotation-box.is-draft')).toHaveCount(2);
  await expect(page.getByRole('textbox', { name: '标注' })).toHaveCount(0);
  await page.keyboard.up(modifier);
  await submitText(page, '两次框选同组');

  await expect
    .poll(() => runtime.selections.get(firstId)?.annotations[0]?.targets)
    .toEqual([
      { kind: 'element', elementId: 'first-note' },
      { kind: 'element', elementId: 'second-note' },
    ]);
  expect(runtime.selections.get(firstId)?.annotations[0]?.boxes).toHaveLength(2);
});

test('@platform-keyboard holding the annotation modifier defers one editor for multiple targets', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  await page.keyboard.down(modifier);
  await clickScore(page, 0.4, 25, { modifiers: [modifier] });
  await clickScore(page, 0.4, 55, { modifiers: [modifier] });
  await expect(page.getByRole('textbox', { name: '标注' })).toHaveCount(0);
  await expect(page.locator('.score-annotation-pin')).toHaveCount(2);
  await expect(page.locator('.score-annotation-pin.is-draft')).toHaveText(['1', '1']);
  await page.keyboard.up(modifier);
  await expect(page.getByRole('textbox', { name: '标注' })).toBeVisible();
  await submitText(page, '这两处一起改');

  await expect(page.getByRole('button', { name: '1. 这两处一起改' })).toHaveCount(2);
  await expect.poll(() => runtime.selections.get(firstId)?.annotations[0]?.targets.length).toBe(2);
});

test('@platform-keyboard modifier-clicking a selected target removes it from the annotation group', async ({
  context,
  page,
}) => {
  const runtime = await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  await page.keyboard.down(modifier);
  await clickScore(page, 0.4, 25, { modifiers: [modifier] });
  await clickScore(page, 0.4, 55, { modifiers: [modifier] });
  const draftPins = page.locator('.score-annotation-pin.is-draft');
  await expect(draftPins).toHaveCount(2);

  await clickScore(page, 0.4, 25, { modifiers: [modifier] });
  await expect(draftPins).toHaveCount(1);
  await clickScore(page, 0.4, 25, { modifiers: [modifier] });
  await expect(draftPins).toHaveCount(2);
  await clickScore(page, 0.4, 25, { modifiers: [modifier] });
  await expect(draftPins).toHaveCount(1);

  await page.keyboard.up(modifier);
  await submitText(page, '只保留第二处');
  await expect.poll(() => runtime.selections.get(firstId)?.annotations[0]?.targets.length).toBe(1);
  expect(runtime.selections.get(firstId)?.annotations[0]?.targets).toEqual([
    {
      kind: 'measure',
      locator: { staffIndex: 1, measureStart: 1, measureEnd: 1, voice: null },
    },
  ]);
});

test('@platform-keyboard measure pins stay inside their measure and draft groups share one color', async ({
  context,
  page,
}) => {
  await mockScoreRuntime(context);
  await page.goto(`/scores?documentId=${firstId}`);
  await enableAnnotations(page);
  await page.keyboard.down(modifier);
  await clickScore(page, 0.4, 25, { modifiers: [modifier] });
  await clickScore(page, 0.4, 55, { modifiers: [modifier] });
  const draftPins = page.locator('.score-annotation-pin.is-draft');
  await expect(draftPins).toHaveCount(2);
  const draftColors = await draftPins.evaluateAll((nodes) =>
    nodes.map((node) => getComputedStyle(node).backgroundColor),
  );
  expect(new Set(draftColors).size).toBe(1);
  await page.keyboard.up(modifier);
  await submitText(page, '同一组');

  const firstPin = page.getByRole('button', { name: '1. 同一组' }).first();
  const pinBox = (await firstPin.boundingBox())!;
  const hostBox = (await page.locator('.page-host').first().boundingBox())!;
  const measure = {
    x0: hostBox.x + hostBox.width * 0.1,
    x1: hostBox.x + hostBox.width * 0.8,
    y0: hostBox.y + (hostBox.height * 20) / 140,
    y1: hostBox.y + (hostBox.height * 30) / 140,
  };
  const pinX = pinBox.x + pinBox.width / 2;
  const pinY = pinBox.y + pinBox.height / 2;
  expect(pinX).toBeGreaterThan(measure.x0);
  expect(pinX).toBeLessThan(measure.x1);
  expect(pinY).toBeGreaterThan(measure.y0);
  expect(pinY).toBeLessThan(measure.y1);
});
