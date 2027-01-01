import { expect, test } from '@playwright/test';

import type { ScorePlayback } from '../../src/generated/protocol.ts';
import {
  note,
  positionedNote,
  rest,
  system,
  measureSpan,
  playback,
  pageWithPlayback,
  pageWithNotes,
} from './playback-fixture.ts';
import { hash } from './score-runtime.ts';

test('clicking one notehead at a shared onset activates only that note', async ({ context }) => {
  const elements = [positionedNote('low', 30, 24, 60), positionedNote('high', 31, 19, 67)];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 67,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['low'],
        pitches: [60],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        elementIds: ['high'],
        pitches: [67],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
    ],
    systems: [system(1, 0, 2)],
  };
  const { page } = await pageWithNotes(context, timeline, elements);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;

  await overlay.click({ position: { x: box.width * 0.31, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="low-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('[data-ossia-graphic="high-graphic"].playback-active')).toHaveCount(0);

  await overlay.click({ position: { x: box.width * 0.32, y: (box.height * 20) / 140 } });
  await expect(page.locator('[data-ossia-graphic="low-graphic"].playback-active')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="high-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('.score-playhead')).toHaveCount(0);
});

test('clicking one notation of the same note activates only that notation', async ({ context }) => {
  const staff = positionedNote('staff-note', 30, 24, 60);
  const tabBase = positionedNote('tab-note', 30, 55, 60);
  const tab = {
    ...tabBase,
    region: {
      ...tabBase.region,
      elementKind: 'TabNoteHead',
      staffIndex: 1,
    },
  };
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['staff-note', 'tab-note'],
        pitches: [60],
        staffIndex: 0,
        voice: 'music',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
    ],
    systems: [system(1, 0, 2)],
  };
  const { page } = await pageWithNotes(context, timeline, [staff, tab]);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;

  await overlay.click({ position: { x: box.width * 0.31, y: (box.height * 56) / 140 } });
  await expect(page.locator('[data-ossia-graphic="tab-note-graphic"].playback-active')).toHaveCount(
    2,
  );
  await expect(
    page.locator('[data-ossia-graphic="staff-note-graphic"].playback-active'),
  ).toHaveCount(0);

  await overlay.click({ position: { x: box.width * 0.31, y: (box.height * 25) / 140 } });
  await expect(
    page.locator('[data-ossia-graphic="staff-note-graphic"].playback-active'),
  ).toHaveCount(2);
  await expect(page.locator('[data-ossia-graphic="tab-note-graphic"].playback-active')).toHaveCount(
    0,
  );
});

test('alt-clicking a note auditions every sounding note at that onset', async ({ context }) => {
  const high = positionedNote('high', 31, 19, 67);
  high.region.staffIndex = 1;
  const elements = [positionedNote('low', 30, 24, 60), high, positionedNote('later', 60, 24, 72)];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 67,
        startSeconds: 0,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 72,
        startSeconds: 1,
        durationSeconds: 0.8,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['low'],
        pitches: [60],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        elementIds: ['high'],
        pitches: [67],
        staffIndex: 1,
        voice: 'lower',
        startSeconds: 0,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        elementIds: ['later'],
        pitches: [72],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 1,
        durationSeconds: 0.8,
      },
    ],
    systems: [system(1, 0, 2)],
  };
  const { page } = await pageWithNotes(context, timeline, elements);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;

  await overlay.click({ position: { x: box.width * 0.31, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="low-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('[data-ossia-graphic="high-graphic"].playback-active')).toHaveCount(0);

  await overlay.click({
    position: { x: box.width * 0.31, y: (box.height * 25) / 140 },
    modifiers: ['Alt'],
  });
  await expect(page.locator('[data-ossia-graphic="low-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('[data-ossia-graphic="high-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('[data-ossia-graphic="later-graphic"].playback-active')).toHaveCount(0);
  await expect(page.locator('.score-playhead')).toHaveCount(0);

  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="low-graphic"].playback-active')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="high-graphic"].playback-active')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="later-graphic"].playback-active')).toHaveCount(2);
});

test('alt-arrow keys audition the previous and next simultaneous onset', async ({ context }) => {
  const elements = [
    positionedNote('first-a', 30, 24, 60),
    positionedNote('first-b', 31, 19, 64),
    positionedNote('next-a', 60, 24, 67),
    positionedNote('next-b', 61, 19, 72),
  ];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 64,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 67,
        startSeconds: 1,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 72,
        startSeconds: 1,
        durationSeconds: 0.8,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['first-a'],
        pitches: [60],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        elementIds: ['first-b'],
        pitches: [64],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        elementIds: ['next-a'],
        pitches: [67],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 1,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        elementIds: ['next-b'],
        pitches: [72],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 1,
        durationSeconds: 0.8,
      },
    ],
    systems: [system(1, 0, 2)],
  };
  const { page } = await pageWithNotes(context, timeline, elements);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;

  await overlay.click({
    position: { x: box.width * 0.31, y: (box.height * 25) / 140 },
    modifiers: ['Alt'],
  });
  await expect(page.locator('[data-ossia-graphic="first-a-graphic"].playback-active')).toHaveCount(
    2,
  );
  await expect(page.locator('[data-ossia-graphic="first-b-graphic"].playback-active')).toHaveCount(
    2,
  );

  await page.keyboard.press('Alt+ArrowRight');
  await expect(page.locator('[data-ossia-graphic="first-a-graphic"].playback-active')).toHaveCount(
    0,
  );
  await expect(page.locator('[data-ossia-graphic="first-b-graphic"].playback-active')).toHaveCount(
    0,
  );
  await expect(page.locator('[data-ossia-graphic="next-a-graphic"].playback-active')).toHaveCount(
    2,
  );
  await expect(page.locator('[data-ossia-graphic="next-b-graphic"].playback-active')).toHaveCount(
    2,
  );

  await page.keyboard.press('Alt+ArrowLeft');
  await expect(page.locator('[data-ossia-graphic="first-a-graphic"].playback-active')).toHaveCount(
    2,
  );
  await expect(page.locator('[data-ossia-graphic="first-b-graphic"].playback-active')).toHaveCount(
    2,
  );
  await expect(page.locator('[data-ossia-graphic="next-a-graphic"].playback-active')).toHaveCount(
    0,
  );
  await expect(page.locator('[data-ossia-graphic="next-b-graphic"].playback-active')).toHaveCount(
    0,
  );
});

test('playback shortcuts do not fire while an annotation input is focused', async ({ context }) => {
  const { page } = await pageWithPlayback(context, playback([system(1, 0, 2)]));
  await page.keyboard.press('e');
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.31, y: (box.height * 25) / 140 } });
  const input = page.getByRole('textbox', { name: '标注' });
  await input.focus();
  await page.keyboard.press('Space');
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('button', { name: '播放', exact: true })).toBeVisible();
  await expect(page.locator('.playback-active')).toHaveCount(0);
  await expect(input).toHaveValue(' ');
});

test('arrow keys audition adjacent notes in the same voice from the latest audition', async ({
  context,
}) => {
  const elements = [
    note('a1', 20, 60),
    note('b1', 32, 62),
    note('a2', 50, 64),
    note('b2', 62, 65),
    note('a3', 80, 67),
  ];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 3,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 62,
        startSeconds: 0.5,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 64,
        startSeconds: 1,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 65,
        startSeconds: 1.5,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 67,
        startSeconds: 2,
        durationSeconds: 0.4,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['a1'],
        pitches: [60],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 0,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        elementIds: ['b1'],
        pitches: [62],
        staffIndex: 0,
        voice: 'lower',
        startSeconds: 0.5,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        elementIds: ['a2'],
        pitches: [64],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 1,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        elementIds: ['b2'],
        pitches: [65],
        staffIndex: 0,
        voice: 'lower',
        startSeconds: 1.5,
        durationSeconds: 0.4,
      },
      {
        partId: 'part',
        elementIds: ['a3'],
        pitches: [67],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 2,
        durationSeconds: 0.4,
      },
    ],
    systems: [system(1, 0, 3)],
  };
  const { page } = await pageWithNotes(context, timeline, elements);
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());

  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="a1-graphic"].playback-active')).toHaveCount(2);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="a1-graphic"].playback-active')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="a2-graphic"].playback-active')).toHaveCount(2);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="a3-graphic"].playback-active')).toHaveCount(2);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="a3-graphic"].playback-active')).toHaveCount(2);
  await page.keyboard.press('ArrowLeft');
  await expect(page.locator('[data-ossia-graphic="a2-graphic"].playback-active')).toHaveCount(2);

  await page.reload();
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('ArrowLeft');
  await expect(page.locator('[data-ossia-graphic="a1-graphic"].playback-active')).toHaveCount(2);

  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.63, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="b2-graphic"].playback-active')).toHaveCount(2);
  await page.keyboard.press('ArrowLeft');
  await expect(page.locator('[data-ossia-graphic="b2-graphic"].playback-active')).toHaveCount(0);
  await expect(page.locator('[data-ossia-graphic="b1-graphic"].playback-active')).toHaveCount(2);
});

test('rests participate in click, arrow and automatic playback without sound', async ({
  context,
}) => {
  const elements = [note('a1', 20, 60), rest('r1', 35), note('a2', 50, 64)];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.1,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 64,
        startSeconds: 1.5,
        durationSeconds: 0.3,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['a1'],
        pitches: [60],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 0,
        durationSeconds: 0.1,
      },
      {
        partId: 'part',
        elementIds: ['r1'],
        pitches: [],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 0.1,
        durationSeconds: 1.4,
      },
      {
        partId: 'part',
        elementIds: ['a2'],
        pitches: [64],
        staffIndex: 0,
        voice: 'Music',
        startSeconds: 1.5,
        durationSeconds: 0.3,
      },
    ],
    systems: [measureSpan(1, 0, 2, 10, 90)],
  };
  const { page } = await pageWithNotes(context, timeline, elements);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.36, y: (box.height * 21) / 140 } });
  await expect(page.locator('[data-ossia-graphic="r1-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('.score-playhead')).toHaveCount(0);

  await overlay.click({ position: { x: box.width * 0.21, y: (box.height * 25) / 140 } });
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="r1-graphic"].playback-active')).toHaveCount(2);
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="a2-graphic"].playback-active')).toHaveCount(2);

  await page.reload();
  await expect(page.locator('.score-image')).toHaveCount(2);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  const line = page.locator('.score-playhead').first();
  await expect
    .poll(async () => {
      const x = Number(await line.getAttribute('x1'));
      return x > 30 && x < 45;
    })
    .toBe(true);
  await page.getByRole('button', { name: '暂停', exact: true }).click();
});

test('alt-clicking a note while paused keeps the paused playhead', async ({ context }) => {
  const elements = [positionedNote('low', 30, 24, 60), positionedNote('high', 31, 19, 67)];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 2,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 67,
        startSeconds: 0,
        durationSeconds: 0.8,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['low'],
        pitches: [60],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
      {
        partId: 'part',
        elementIds: ['high'],
        pitches: [67],
        staffIndex: 0,
        voice: 'lower',
        startSeconds: 0,
        durationSeconds: 0.8,
      },
    ],
    systems: [system(1, 0, 2)],
  };
  const { page } = await pageWithNotes(context, timeline, elements);
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  await page.getByRole('button', { name: '暂停', exact: true }).click();

  const line = page.locator('.score-playhead').first();
  const pausedX = await line.getAttribute('x1');
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({
    position: { x: box.width * 0.31, y: (box.height * 25) / 140 },
    modifiers: ['Alt'],
  });

  await expect(page.locator('[data-ossia-graphic="low-graphic"].playback-active')).toHaveCount(2);
  await expect(page.locator('[data-ossia-graphic="high-graphic"].playback-active')).toHaveCount(2);
  expect(await line.getAttribute('x1')).toBe(pausedX);
});

test('arrow keys seek by measure during playback without changing the audition anchor', async ({
  context,
}) => {
  const elements = [
    note('a1', 20, 60),
    note('b1', 32, 62),
    note('a2', 50, 64),
    note('b2', 62, 65),
    note('a3', 80, 67),
  ];
  const timeline: ScorePlayback = {
    renderKey: hash,
    sourceHash: hash,
    durationSeconds: 3,
    parts: [{ id: 'part', name: 'Piano', instrument: 'piano' }],
    notes: [
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 60,
        startSeconds: 0,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 62,
        startSeconds: 0.5,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 64,
        startSeconds: 1,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 65,
        startSeconds: 1.5,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        instrument: 'piano' as const,
        pitch: 67,
        startSeconds: 2,
        durationSeconds: 0.6,
      },
    ],
    groups: [
      {
        partId: 'part',
        elementIds: ['a1'],
        pitches: [60],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 0,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        elementIds: ['b1'],
        pitches: [62],
        staffIndex: 0,
        voice: 'lower',
        startSeconds: 0.5,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        elementIds: ['a2'],
        pitches: [64],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 1,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        elementIds: ['b2'],
        pitches: [65],
        staffIndex: 0,
        voice: 'lower',
        startSeconds: 1.5,
        durationSeconds: 0.6,
      },
      {
        partId: 'part',
        elementIds: ['a3'],
        pitches: [67],
        staffIndex: 0,
        voice: 'upper',
        startSeconds: 2,
        durationSeconds: 0.6,
      },
    ],
    systems: [
      measureSpan(1, 0, 1, 10, 40),
      measureSpan(2, 1, 2, 40, 80),
      measureSpan(3, 2, 3, 80, 90),
    ],
  };
  timeline.durationSeconds *= 20;
  for (const note of timeline.notes) {
    note.startSeconds *= 20;
    note.durationSeconds *= 20;
  }
  for (const group of timeline.groups) {
    if (group.startSeconds !== null) group.startSeconds *= 20;
    if (group.durationSeconds !== null) group.durationSeconds *= 20;
  }
  for (const span of timeline.systems) {
    span.startSeconds *= 20;
    span.endSeconds *= 20;
  }
  const { page } = await pageWithNotes(context, timeline, elements);
  const overlay = page.locator('.overlay').first();
  const box = (await overlay.boundingBox())!;
  await overlay.click({ position: { x: box.width * 0.33, y: (box.height * 25) / 140 } });
  await expect(page.locator('[data-ossia-graphic="b1-graphic"].playback-active')).toHaveCount(2);

  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible({
    timeout: 20_000,
  });
  const line = page.locator('.score-playhead').first();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => Number(await line.getAttribute('x1'))).toBeGreaterThan(45);
  await page.keyboard.press('ArrowLeft');
  await expect.poll(async () => Number(await line.getAttribute('x1'))).toBeLessThan(40);

  await page.getByRole('button', { name: '暂停', exact: true }).click();
  await expect(page.getByRole('button', { name: '播放', exact: true })).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-ossia-graphic="b2-graphic"].playback-active')).toHaveCount(2);
});
