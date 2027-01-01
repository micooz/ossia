import { expect, test } from '@playwright/test';

import { pageWithPlayback, playback, system } from './playback-fixture.ts';
import { firstId, secondId } from './score-runtime.ts';
import { viewerModuleUrl } from './viewer-module.ts';

function practiceScore() {
  const timeline = playback([system(1, 0, 8)]);
  timeline.durationSeconds = 8;
  timeline.beats = Array.from({ length: 16 }, (_, index) => ({
    index: index % 4,
    count: 4,
    startSeconds: index / 2,
    bpm: 120,
    denominator: 4,
    dotted: false,
  }));
  return timeline;
}

test('tempo controls keep keyboard focus without outlines', async ({ context }) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const trigger = page.locator('.tempo-trigger');
  await trigger.press('Enter');
  const panel = page.locator('.tempo-panel');
  await expect(panel).toBeVisible();
  for (const control of await panel.locator('button, input, [role="slider"]').all()) {
    await control.focus();
    await expect(control).toBeFocused();
    await expect(control).toHaveCSS('outline-style', 'none', { timeout: 500 });
  }
  await page.keyboard.press('Escape');
  await expect(trigger).toBeFocused();
  await expect(trigger).toHaveCSS('outline-style', 'none');
});

test('toolbar tips leave metronome and loop shortcuts available', async ({ context }) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const tempo = page.locator('.tempo-trigger');
  await tempo.hover();
  await expect(page.getByRole('tooltip', { name: '速度与节拍器（M）' })).toBeVisible();
  await page.keyboard.press('m');
  await expect(tempo).toHaveAttribute('data-clicking', 'true');
  const loop = page.locator('.score-loop-toggle');
  await loop.hover();
  await expect(page.getByRole('tooltip', { name: /循环播放/ })).toBeVisible();
  await page.keyboard.press('l');
  await expect(loop).toHaveAttribute('aria-pressed', 'true');
  await page.mouse.move(10, 100);
  await page.keyboard.press('Escape');
  await expect(loop).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('tooltip')).toBeHidden();
});

test('toolbar hints stay hidden until the tempo panel closes', async ({ context }) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const play = page.locator('.score-playback-toggle');
  const hint = page.getByRole('tooltip');
  const trigger = page.locator('.tempo-trigger');
  await trigger.hover();
  await expect(trigger).toHaveAttribute('data-tooltip', '速度与节拍器（M）');
  await trigger.click();
  await play.hover();
  await expect(page.locator('.tempo-panel')).toBeVisible();
  await expect(hint).toBeHidden();
  await page.keyboard.press('Escape');
  await expect(page.locator('.tempo-panel')).toBeHidden();
  await play.hover();
  await expect(
    page.getByRole('tooltip', { name: (await play.getAttribute('data-tooltip'))! }),
  ).toBeVisible();
});

test('drawing panels suppress neighboring hints and tempo switches have hover padding', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const play = page.locator('.score-playback-toggle');
  for (const name of ['画笔', '橡皮擦']) {
    await page.getByRole('button', { name, exact: true }).click();
    await expect(page.locator('.score-drawing-options')).toBeVisible();
    await play.hover();
    await expect(page.getByRole('tooltip')).toBeHidden();
  }
  await page.keyboard.press('Escape');
  await page.locator('.tempo-trigger').click();
  for (const row of await page.locator('.tempo-switch').all()) {
    await expect(row.locator('.switch')).toHaveCSS('width', '38px');
    await expect(row.locator('.switch')).toHaveCSS('height', '22px');
    await row.hover();
    const padding = await row.evaluate((element) => {
      const style = getComputedStyle(element);
      return Math.min(parseFloat(style.paddingLeft), parseFloat(style.paddingRight));
    });
    expect(padding).toBeGreaterThanOrEqual(8);
  }
});

test('the metronome runs without samples, follows playback and survives pause', async ({
  context,
}) => {
  await context.addInitScript(() => {
    OscillatorNode.prototype.start = function (when) {
      document.body.dataset.pulses = String(Number(document.body.dataset.pulses ?? 0) + 1);
      AudioScheduledSourceNode.prototype.start.call(this, when);
    };
  });
  const { page } = await pageWithPlayback(context, practiceScore());
  const click = page.getByRole('button', { name: '速度与节拍器' });
  const play = page.getByRole('button', { name: '播放', exact: true });
  await click.click();
  await expect(click).toHaveAttribute('data-clicking', 'false');
  await page.getByRole('button', { name: '开始', exact: true }).click();
  await page.keyboard.press('Escape');
  const pulses = async () => Number(await page.locator('body').getAttribute('data-pulses'));
  await expect.poll(pulses).toBeGreaterThan(1);
  await expect(play).toBeVisible();
  await play.click();
  const pause = page.getByRole('button', { name: '暂停', exact: true });
  await expect(pause).toBeVisible();
  await page.locator('.tempo-trigger').click();
  await page.getByRole('button', { name: '75%' }).click();
  await expect(page.getByRole('textbox', { name: '每分钟拍数' })).toHaveValue('90');

  await page.keyboard.press('Escape');
  await pause.click();
  const count = await pulses();
  await expect.poll(pulses).toBeGreaterThan(count);
  await play.click();
  await expect(pause).toBeVisible();
  await page.keyboard.press('m');
  await expect(pause).toBeVisible();
  await expect(click).toHaveAttribute('data-clicking', 'false');
  const stopped = await pulses();
  await page.waitForTimeout(800);
  expect(await pulses()).toBe(stopped);
});

test('playback speed stays independent when BPM is changed manually', async ({ context }) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const trigger = page.locator('.tempo-trigger');
  await trigger.click();
  const percent = page.getByRole('textbox', { name: '速度百分比' });
  await percent.click();
  await percent.fill('60');
  await percent.press('Enter');
  const linked = page.getByRole('switch', { name: '跟随乐谱速度' });
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  await expect(bpm).toHaveValue('72');
  await bpm.click();
  await bpm.fill('80');
  await bpm.press('Enter');
  await expect(linked).not.toBeChecked();
  await expect(trigger).toHaveText('');
  await expect(percent).toHaveValue('60');
  await page.getByLabel('速度百分比 · 加快', { exact: true }).click();
  await expect(percent).toHaveValue('65');
  await percent.press('ArrowLeft');
  await expect(percent).toHaveValue('64');
  await page.getByRole('button', { name: '原速', exact: true }).click();
  await expect(percent).toHaveValue('100');
  await expect(bpm).toHaveValue('80');
  await linked.click();
  await expect(bpm).toHaveValue('120');
  await page.emulateMedia({ colorScheme: 'dark' });
  await page.setViewportSize({ width: 320, height: 640 });
  await expect(page.locator('.tempo-panel')).toBeInViewport({ ratio: 1 });
});

test('dragging the tempo adjusts live, snaps at original speed and releases without editing', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  await page.locator('.tempo-trigger').click();
  await expect(page.getByRole('slider')).toHaveCount(2);
  await page.getByRole('button', { name: '75%' }).click();
  const percent = page.getByRole('textbox', { name: '速度百分比' });
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  const linked = page.getByRole('switch', { name: '跟随乐谱速度' });
  const box = (await percent.boundingBox())!;
  const x = box.x + box.width / 2,
    y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 3, y);
  await expect(percent).toHaveValue('75');
  await page.mouse.move(x + 52, y);
  await expect(percent).toHaveValue('100');
  await expect(bpm).toHaveValue('120');
  await expect(page.locator('.tempo-value i')).toBeVisible();
  await page.mouse.move(x + 84, y);
  await page.mouse.up();
  await expect(percent).toHaveValue('115');
  await expect(bpm).toHaveValue('138');
  await expect(percent).not.toBeFocused();
  await expect(page.locator('.tempo-value i')).toHaveCount(0);
  const beat = (await bpm.boundingBox())!;
  await page.mouse.move(beat.x + 10, beat.y + 10);
  await page.mouse.down();
  await page.mouse.move(beat.x - 30, beat.y + 10);
  await page.mouse.up();
  await expect(bpm).toHaveValue('120');
  await expect(linked).not.toBeChecked();
  await expect(percent).toHaveValue('115');
});

test('click selects the number, Escape discards edits, arrows step by one and typing respects limits', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  await page.locator('.tempo-trigger').click();
  const percent = page.getByRole('textbox', { name: '速度百分比' });
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  await percent.click();
  await expect(percent).toBeFocused();
  await page.keyboard.type('82');
  await expect(percent).toHaveValue('82');
  await page.keyboard.press('Escape');
  await expect(percent).toHaveValue('100');
  await expect(percent).not.toBeFocused();
  await percent.press('ArrowUp');
  await expect(percent).toHaveValue('101');
  await percent.fill('210');
  await percent.press('Enter');
  await expect(percent).toHaveValue('200');
  await expect(page.getByLabel('速度百分比 · 加快')).toBeDisabled();
  await bpm.click();
  await bpm.fill('1');
  await bpm.press('Enter');
  await expect(bpm).toHaveValue('20');
  await expect(page.getByLabel('每分钟拍数 · 减慢')).toBeDisabled();
  await bpm.press('ArrowRight');
  await expect(bpm).toHaveValue('21');
  await bpm.press('ArrowDown');
  await expect(bpm).toHaveValue('20');
});

test('holding a step button accelerates and stops on release without an extra step', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  await page.locator('.tempo-trigger').click();
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  const plus = page.getByLabel('每分钟拍数 · 加快');
  await plus.hover();
  await page.clock.install();
  await page.clock.pauseAt(new Date(Date.now() + 1000));
  await page.mouse.down();
  await page.clock.runFor(600);
  await expect(bpm).toHaveValue('122');
  await page.clock.runFor(600);
  const held = Number(await bpm.inputValue());
  expect(held).toBeGreaterThan(126);
  await page.mouse.up();
  await page.clock.runFor(600);
  await expect(bpm).toHaveValue(String(held));
  await page.clock.resume();
  await plus.click();
  await expect(bpm).toHaveValue(String(held + 1));
});

test('tempo preferences survive reload and version changes without starting the click', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const trigger = page.getByRole('button', { name: '速度与节拍器' });
  const volume = page.getByRole('slider', { name: '节拍器音量' });
  const scoreVolume = page.getByRole('slider', { name: '乐谱音量' });
  const percent = page.getByRole('textbox', { name: '速度百分比' });
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  const follow = page.getByRole('switch', { name: '跟随乐谱速度' });
  await trigger.click();
  const visual = page.getByRole('switch', { name: '视觉节拍' });
  await expect(visual).not.toBeChecked();
  await visual.click();
  await page.getByRole('button', { name: '75%' }).click();
  await bpm.click();
  await bpm.fill('83');
  await bpm.press('Enter');
  await volume.press('ArrowLeft');
  await scoreVolume.press('Home');
  await page.locator('.tempo-start').click();
  await expect(trigger).toHaveAttribute('data-clicking', 'true');
  const checkSaved = async () => {
    await trigger.click();
    await expect(trigger).toHaveAttribute('data-clicking', 'false');
    await expect(percent).toHaveValue('75');
    await expect(bpm).toHaveValue('83');
    await expect(follow).not.toBeChecked();
    await expect(volume).toHaveAttribute('aria-valuenow', '99');
    await expect(scoreVolume).toHaveAttribute('aria-valuetext', '0%');
    await expect(visual).toBeChecked();
  };
  await page.reload();
  await checkSaved();
  await page.keyboard.press('Escape');
  await page.locator('.score-version-trigger').click();
  await page.getByRole('menuitemradio', { name: /版本 1/ }).click();
  await expect(page.getByRole('button', { name: '恢复至此版本' })).toBeVisible();
  await checkSaved();
  await page.goto('/scores?documentId=' + secondId);
  await trigger.click();
  await expect(percent).toHaveValue('100');
  await expect(follow).toBeChecked();
  await expect(volume).toHaveAttribute('aria-valuenow', '100');
  await expect(scoreVolume).toHaveAttribute('aria-valuetext', '100%');
  await scoreVolume.press('ArrowLeft');
  await expect(visual).not.toBeChecked();
  await page.getByRole('button', { name: '50%' }).click();
  await page.goto('/scores?documentId=' + firstId);
  await checkSaved();
  await follow.click();
  await page.reload();
  await trigger.click();
  await expect(follow).toBeChecked();
  await expect(bpm).toHaveValue('90');
});

test('mute buttons restore each level after reopening the panel or reloading', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const trigger = page.locator('.tempo-trigger');
  const score = page.getByRole('slider', { name: '乐谱音量' });
  const click = page.getByRole('slider', { name: '节拍器音量' });
  await trigger.click();
  await score.press('ArrowLeft');
  await click.press('PageDown');
  await page.getByRole('button', { name: '将乐谱静音' }).click();
  await expect(score).toHaveAttribute('aria-valuenow', '0');
  await expect(click).toHaveAttribute('aria-valuenow', '90');
  await page.getByRole('button', { name: '将节拍器静音' }).press('Space');
  await expect(click).toHaveAttribute('aria-valuenow', '0');
  await page.reload();
  await trigger.click();
  await page.getByRole('button', { name: '取消乐谱静音' }).click();
  await expect(score).toHaveAttribute('aria-valuenow', '99');
  await expect(click).toHaveAttribute('aria-valuenow', '0');
  await page.getByRole('button', { name: '取消节拍器静音' }).press('Enter');
  await expect(click).toHaveAttribute('aria-valuenow', '90');
  await page.getByRole('button', { name: '将节拍器静音' }).click();
  await click.press('ArrowRight');
  await expect(click).toHaveAttribute('aria-valuenow', '1');
  await page.getByRole('button', { name: '将节拍器静音' }).click();
  await page.keyboard.press('Escape');
  await trigger.click();
  await page.getByRole('button', { name: '取消节拍器静音' }).click();
  await expect(click).toHaveAttribute('aria-valuenow', '1');
});

test('score volume changes a sustained note independently of the metronome', async ({
  context,
}) => {
  const timeline = practiceScore();
  timeline.notes = [{ ...timeline.notes[0]!, durationSeconds: 8 }];
  const { page } = await pageWithPlayback(context, timeline);
  const trigger = page.locator('.tempo-trigger');
  const scoreVolume = page.getByRole('slider', { name: '乐谱音量' });
  const clickVolume = page.getByRole('slider', { name: '节拍器音量' });
  await trigger.click();
  await scoreVolume.press('Home');
  await page.locator('.tempo-start').click();
  await page.keyboard.press('Escape');
  await page.locator('.score-playback-toggle').click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();

  const output = await page.evaluateHandle(
    async (path) => {
      const { scoreAudio }: typeof import('@ossia/viewer/scoreAudio.ts') = await import(path);
      const { master, context } = await scoreAudio.load();
      const analyser = context.createAnalyser();
      master.connect(analyser);
      return { master, analyser };
    },
    await viewerModuleUrl(page, 'scoreAudio.ts'),
  );
  const audible = () =>
    output.evaluate(({ analyser }) => {
      const samples = new Float32Array(analyser.fftSize);
      analyser.getFloatTimeDomainData(samples);
      return samples.some((sample) => sample !== 0);
    });
  expect(await output.evaluate(({ master }) => master.gain.value)).toBe(0);
  await trigger.click();
  await page.getByRole('button', { name: '取消乐谱静音' }).click();
  await expect.poll(audible).toBe(true);
  await expect(clickVolume).toHaveAttribute('aria-valuetext', '100%');
  await page.getByRole('button', { name: '将节拍器静音' }).click();
  expect(await output.evaluate(({ master }) => master.gain.value)).toBe(1);
  await clickVolume.press('End');
  await page.getByRole('button', { name: '将乐谱静音' }).click();
  await expect.poll(audible).toBe(false);
  await expect(trigger).toHaveAttribute('data-clicking', 'true');
  await expect(clickVolume).toHaveAttribute('aria-valuetext', '100%');
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
});

test('half speed keeps samples in tune and both clocks agree on attacks', async ({ context }) => {
  await context.addInitScript(() => {
    const sourceStart = Object.getOwnPropertyDescriptor(AudioBufferSourceNode.prototype, 'start')!;
    AudioBufferSourceNode.prototype.start = new Proxy(sourceStart.value, {
      apply(target, source: AudioBufferSourceNode, args: number[]) {
        const marker = document.createElement('i');
        marker.dataset.attack = String(args[0]);
        marker.dataset.rate = String(source.playbackRate.value);
        document.body.append(marker);
        return Reflect.apply(target, source, args);
      },
    });
    OscillatorNode.prototype.start = function (when) {
      const marker = document.createElement('i');
      marker.dataset.click = String(when);
      document.body.append(marker);
      AudioScheduledSourceNode.prototype.start.call(this, when);
    };
  });
  const timeline = practiceScore();
  timeline.notes[1]!.pitch = 60;
  const { page } = await pageWithPlayback(context, timeline);
  await page.locator('.tempo-trigger').click();
  await page.getByRole('button', { name: '50%' }).click();
  await page.keyboard.press('Escape');
  await page.keyboard.press('m');
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.locator('[data-attack]')).toHaveCount(2);
  const attacks = await page
    .locator('[data-attack]')
    .evaluateAll((nodes) => nodes.map((n) => Number(n.getAttribute('data-attack'))));
  expect(attacks[1]! - attacks[0]!).toBeCloseTo(2, 2);
  await expect(page.locator('[data-attack]').first()).toHaveAttribute('data-rate', '1');
  await expect
    .poll(async () =>
      page
        .locator('[data-click]')
        .evaluateAll(
          (nodes, times) =>
            times.every((t) =>
              nodes.some((n) => Math.abs(Number(n.getAttribute('data-click')) - t) < 0.005),
            ),
          attacks,
        ),
    )
    .toBe(true);
});

test('manual pulse spacing survives starting and slowing playback until linked again', async ({
  context,
}) => {
  await context.addInitScript(() => {
    OscillatorNode.prototype.start = function (when) {
      const pulse = document.createElement('i');
      pulse.dataset.pulseTime = String(when);
      document.body.append(pulse);
      AudioScheduledSourceNode.prototype.start.call(this, when);
    };
  });
  const { page } = await pageWithPlayback(context, practiceScore());
  const click = page.getByRole('button', { name: '速度与节拍器' });
  await click.click();
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  await bpm.click();
  await bpm.fill('80');
  await bpm.press('Enter');
  await page.locator('.tempo-start').click();
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  await page.locator('.tempo-trigger').click();
  await page.getByRole('button', { name: '50%' }).click();
  await expect(bpm).toHaveValue('80');
  const times = () =>
    page
      .locator('[data-pulse-time]')
      .evaluateAll((nodes) => nodes.map((n) => Number(n.getAttribute('data-pulse-time'))));
  const before = (await times()).length;
  await expect.poll(async () => (await times()).length).toBeGreaterThanOrEqual(before + 2);
  const manual = await times();
  expect(manual[before + 1]! - manual[before]!).toBeCloseTo(0.75, 3);
  await page.getByRole('switch', { name: '跟随乐谱速度' }).click();
  await expect(bpm).toHaveValue('60');
  const after = (await times()).length;
  await expect.poll(async () => (await times()).length).toBeGreaterThanOrEqual(after + 2);
  const linked = await times();
  expect(linked[after + 1]! - linked[after]!).toBeCloseTo(1, 3);
});

test('beat dots toggle accents without skipping clicks and remember an empty pattern per score', async ({
  context,
}) => {
  await context.addInitScript(() => {
    const method = Object.getOwnPropertyDescriptor(AudioParam.prototype, 'setValueAtTime')!;
    AudioParam.prototype.setValueAtTime = new Proxy(method.value, {
      apply(target, param, args: number[]) {
        if (args[0]! > 1) {
          const marker = document.createElement('i');
          marker.dataset.frequency = String(args[0]);
          marker.dataset.when = String(args[1]);
          document.body.append(marker);
        }
        return Reflect.apply(target, param, args);
      },
    });
  });
  const { page } = await pageWithPlayback(context, practiceScore());
  const trigger = page.getByRole('button', { name: '速度与节拍器' });
  const first = page.getByRole('button', { name: '第 1 拍重音' });
  const second = page.getByRole('button', { name: '第 2 拍重音' });
  await trigger.click();
  await expect(first).toHaveAttribute('aria-pressed', 'true');
  for (const dot of [first, second]) {
    await dot.hover();
    await expect(dot).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)', { timeout: 500 });
  }
  await first.click();
  await expect(first).toHaveAttribute('aria-pressed', 'false');
  await page.locator('.tempo-start').click();
  const tones = page.locator('[data-frequency]');
  await expect.poll(() => tones.count()).toBeGreaterThanOrEqual(4);
  const normal = await tones.first().getAttribute('data-frequency');
  expect(
    await tones.evaluateAll((nodes) =>
      nodes.slice(0, 4).map((n) => n.getAttribute('data-frequency')),
    ),
  ).toEqual(Array(4).fill(normal));
  await first.click();
  await expect
    .poll(async () =>
      tones.evaluateAll(
        (nodes) => new Set(nodes.map((n) => n.getAttribute('data-frequency'))).size,
      ),
    )
    .toBe(2);
  await first.click();
  await page.reload();
  await trigger.click();
  await expect(first).toHaveAttribute('aria-pressed', 'false');
  await second.press('Space');
  await expect(second).toHaveAttribute('aria-pressed', 'true');
  await page.goto('/scores?documentId=' + secondId);
  await trigger.click();
  await expect(first).toHaveAttribute('aria-pressed', 'true');
  await expect(second).toHaveAttribute('aria-pressed', 'false');
  await page.goto('/scores?documentId=' + firstId);
  await trigger.click();
  await expect(first).toHaveAttribute('aria-pressed', 'false');
  await expect(second).toHaveAttribute('aria-pressed', 'true');
});

test('visual beats stay on the workspace with the panel closed and volume at zero', async ({
  context,
}) => {
  const { page } = await pageWithPlayback(context, practiceScore());
  const trigger = page.getByRole('button', { name: '速度与节拍器' });
  const frame = page.locator('.score-beat-frame');
  const visual = page.getByRole('switch', { name: '视觉节拍' });
  await trigger.click();
  await page.getByRole('slider', { name: '节拍器音量' }).press('Home');
  await page.locator('.tempo-start').click();
  await expect(frame).toHaveCount(0);
  await visual.click();
  await page.keyboard.press('Escape');
  await expect(frame).toHaveCSS('pointer-events', 'none');
  expect(await frame.boundingBox()).toEqual(await page.locator('.score-workspace').boundingBox());
  await expect
    .poll(() => frame.evaluate((node) => Number(getComputedStyle(node).opacity)), {
      intervals: [40],
    })
    .toBeGreaterThan(0);
  await trigger.click();
  await visual.click();
  await expect(frame).toHaveCount(0);
  await expect(trigger).toHaveAttribute('data-clicking', 'true');
  await visual.click();
  await page.locator('.tempo-start').click();
  await expect(frame).toHaveCount(0);
});

test.describe('touch visual beats', () => {
  test.use({ hasTouch: true, isMobile: true, viewport: { width: 390, height: 844 } });

  test('ordinary pulses remain visible at 100 ms and fade before the next fast click', async ({
    context,
  }) => {
    const timeline = practiceScore();
    const { page } = await pageWithPlayback(context, timeline);
    await page.locator('.tempo-trigger').tap();
    await page.getByRole('switch', { name: '视觉节拍' }).tap();
    await page.getByRole('button', { name: '第 1 拍重音' }).tap();
    await page.locator('.tempo-start').tap();
    const frame = page.locator('.score-beat-frame');
    const sample = () =>
      frame.evaluate((node) => {
        const animation = node.getAnimations().at(-1);
        if (!animation) return 0;
        animation.pause();
        animation.currentTime = 100;
        return Number(getComputedStyle(node).opacity);
      });
    await expect.poll(sample, { intervals: [40] }).toBeGreaterThan(0.5);
    await page.locator('.tempo-start').tap();
    const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
    await bpm.click();
    await bpm.fill('300');
    await bpm.press('Enter');
    await page.locator('.tempo-start').tap();
    await expect
      .poll(
        () => frame.evaluate((node) => node.getAnimations().at(-1)?.effect?.getTiming().duration),
        { intervals: [40] },
      )
      .toBeCloseTo(160);
  });
});

test.describe('tablet tempo panel', () => {
  test.use({ hasTouch: true, isMobile: true, viewport: { width: 820, height: 1180 } });

  test('only the active editor accepts native stylus handwriting', async ({ context }) => {
    const { page } = await pageWithPlayback(context, practiceScore());
    await page.locator('.tempo-trigger').tap();
    const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
    const nativeTouch = (name: string, touchType = 'stylus') =>
      page.getByRole('textbox', { name }).evaluate((target, type) => {
        const event = new Event('touchstart', { bubbles: true, cancelable: true });
        const touches = [{ touchType: type }];
        Object.defineProperties(event, {
          touches: { value: touches },
          changedTouches: { value: touches },
        });
        return target.dispatchEvent(event);
      }, touchType);
    expect(await nativeTouch('每分钟拍数', 'direct')).toBe(true);
    expect(await nativeTouch('每分钟拍数')).toBe(false);
    await bpm.tap();
    expect(await nativeTouch('每分钟拍数')).toBe(true);
    expect(await nativeTouch('速度百分比')).toBe(false);
    await bpm.press('Escape');
    expect(await nativeTouch('每分钟拍数')).toBe(false);
  });

  test('pen strokes edit only after a tap, never while adjusting the tempo', async ({
    context,
  }) => {
    const { page } = await pageWithPlayback(context, practiceScore());
    await page.locator('.tempo-trigger').tap();
    const cdp = await context.newCDPSession(page);
    const percent = page.getByRole('textbox', { name: '速度百分比' });
    const box = (await percent.boundingBox())!;
    const pen = (type: 'mousePressed' | 'mouseMoved' | 'mouseReleased', dx = 0) =>
      cdp.send('Input.dispatchMouseEvent', {
        type,
        pointerType: 'pen',
        button: 'left',
        buttons: type === 'mouseReleased' ? 0 : 1,
        clickCount: 1,
        x: box.x + box.width / 2 + dx,
        y: box.y + box.height / 2,
      });

    await pen('mousePressed');
    await pen('mouseReleased');
    await expect(percent).toBeFocused();
    await expect(percent).toBeEditable();
    // The first handwriting stroke can arrive before the system inserts any text.
    await pen('mousePressed');
    await pen('mouseMoved', 14);
    await pen('mouseReleased', 14);
    await expect(percent).toHaveValue('100');
    await expect(percent).toBeFocused();
    await percent.fill('90');
    await percent.press('Enter');

    await expect(percent).not.toBeEditable();
    await pen('mousePressed');
    await pen('mouseMoved', -44);
    await expect(percent).not.toBeEditable();
    await expect(percent).toHaveValue('70');
    await pen('mouseReleased', -44);
    await expect(percent).not.toBeFocused();
    await pen('mousePressed');
    await pen('mouseReleased', 24);
    await expect(percent).toHaveValue('80');
    await expect(percent).not.toBeEditable();
  });

  test('touch drags avoid text editing and a cancelled BPM drag restores follow mode', async ({
    context,
  }) => {
    const { page } = await pageWithPlayback(context, practiceScore());
    await page.locator('.tempo-trigger').tap();
    const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
    const follow = page.getByRole('switch', { name: '跟随乐谱速度' });
    const box = (await bpm.boundingBox())!;
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    const cdp = await context.newCDPSession(page);
    for (const type of ['touchCancel', 'touchEnd'] as const) {
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [{ x: x + 44, y }],
      });
      await expect(bpm).toHaveValue('140');
      await expect(follow).not.toBeChecked();
      await cdp.send('Input.dispatchTouchEvent', { type, touchPoints: [] });
      await expect(bpm).not.toBeFocused();
      await expect(bpm).toHaveValue(type === 'touchCancel' ? '120' : '140');
      await expect(follow).toBeChecked({ checked: type === 'touchCancel' });
    }
  });

  test('touch targets separate tempo steps, presets and score volume', async ({ context }) => {
    const { page } = await pageWithPlayback(context, practiceScore());
    const trigger = page.locator('.tempo-trigger');
    await trigger.tap();
    expect((await trigger.boundingBox())!.height).toBeGreaterThanOrEqual(44);
    const preset = page.getByRole('button', { name: '75%' });
    const plus = page.getByLabel('速度百分比 · 加快', { exact: true });
    const percent = page.getByRole('textbox', { name: '速度百分比' });
    const p = (await preset.boundingBox())!;
    const b = (await plus.boundingBox())!;
    expect(p.height).toBeLessThanOrEqual(30);
    expect(b.height).toBeGreaterThanOrEqual(44);
    await page.touchscreen.tap(p.x + p.width / 2, p.y - 6);
    await expect(percent).toHaveValue('75');
    await page.touchscreen.tap(b.x + b.width - 4, b.y + b.height / 2);
    await expect(percent).toHaveValue('80');
    await percent.tap();
    await expect(percent).toBeFocused();
    await percent.fill('113');
    await percent.press('Enter');
    await expect(percent).toHaveValue('113');
    const volume = (await page.locator('.tempo-volume .tempo-rail').first().boundingBox())!;
    await page.touchscreen.tap(volume.x + volume.width / 2, volume.y + 2);
    await page.getByRole('button', { name: '将乐谱静音' }).tap();
    await expect(page.getByRole('slider', { name: '乐谱音量' })).toHaveAttribute(
      'aria-valuetext',
      '0%',
    );
    await page.getByRole('button', { name: '取消乐谱静音' }).tap();
    await expect(page.getByRole('slider', { name: '乐谱音量' })).toHaveAttribute(
      'aria-valuetext',
      '50%',
    );
    await expect(percent).toHaveValue('113');
  });
});

test('manual BPM follows meter changes and restarts the accent cycle without retiming clicks', async ({
  context,
}) => {
  await context.addInitScript(() => {
    const tones = new WeakMap<AudioParam, number>();
    const method = Object.getOwnPropertyDescriptor(AudioParam.prototype, 'setValueAtTime')!;
    AudioParam.prototype.setValueAtTime = new Proxy(method.value, {
      apply(target, param: AudioParam, args: number[]) {
        tones.set(param, args[0]!);
        return Reflect.apply(target, param, args);
      },
    });
    OscillatorNode.prototype.start = function (when) {
      const pulse = document.createElement('i');
      pulse.dataset.manualTime = String(when);
      pulse.dataset.tone = String(tones.get(this.frequency));
      document.body.append(pulse);
      AudioScheduledSourceNode.prototype.start.call(this, when);
    };
  });
  const timeline = practiceScore();
  timeline.beats = Array.from({ length: 13 }, (_, i) => ({
    count: i < 4 ? 4 : 3,
    denominator: 4,
    dotted: false,
    index: i < 4 ? i : (i - 4) % 3,
    bpm: i < 4 ? 120 : 90,
    startSeconds: i < 4 ? i * 0.5 : 2 + ((i - 4) * 2) / 3,
  }));
  const { page } = await pageWithPlayback(context, timeline);
  await page.locator('.tempo-trigger').click();
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  await bpm.click();
  await bpm.fill('150');
  await bpm.press('Enter');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '播放', exact: true }).click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  await page.locator('.tempo-trigger').click();
  await page.locator('.tempo-start').click();
  const dots = page.locator('.tempo-pulses button');
  await expect(dots).toHaveCount(4);
  await expect(dots).toHaveCount(3);
  await expect(bpm).toHaveValue('150');
  const markers = page.locator('[data-manual-time]');
  await expect.poll(() => markers.count()).toBeGreaterThanOrEqual(10);
  const pulses = await markers.evaluateAll((nodes) =>
    nodes.map((node) => ({
      time: Number(node.getAttribute('data-manual-time')),
      tone: Number(node.getAttribute('data-tone')),
    })),
  );
  for (let i = 1; i < pulses.length; i++)
    expect(pulses[i]!.time - pulses[i - 1]!.time).toBeCloseTo(0.4, 4);
  const tail = pulses.slice(-4);
  expect(tail[0]!.tone).toBe(tail[3]!.tone);
  expect(new Set(tail.map((p) => p.tone)).size).toBe(2);
});

test('natural completion keeps the final pulse and meter until playback restarts', async ({
  context,
}) => {
  await context.addInitScript(() => {
    OscillatorNode.prototype.start = function (when) {
      const marker = document.createElement('i');
      marker.dataset.tick = String(when);
      document.body.append(marker);
      AudioScheduledSourceNode.prototype.start.call(this, when);
    };
  });
  const timeline = practiceScore();
  timeline.durationSeconds = 2.5;
  timeline.beats = Array.from({ length: 7 }, (_, i) => ({
    index: i < 4 ? i : i - 4,
    count: i < 4 ? 4 : 3,
    denominator: 4,
    dotted: false,
    startSeconds: i < 4 ? i / 4 : 1 + (i - 4) / 2,
    bpm: i < 4 ? 240 : 120,
  }));
  const { page } = await pageWithPlayback(context, timeline);
  const play = page.getByRole('button', { name: '播放', exact: true });
  const trigger = page.locator('.tempo-trigger');
  const bpm = page.getByRole('textbox', { name: '每分钟拍数' });
  await page.keyboard.press('m');
  await expect(trigger).toHaveAttribute('data-clicking', 'true');
  await play.click();
  await expect(page.getByRole('button', { name: '暂停', exact: true })).toBeVisible();
  await expect(play).toBeVisible();
  await trigger.click();
  await expect(bpm).toHaveValue('120', { timeout: 800 });
  await expect(page.locator('.tempo-pulses button')).toHaveCount(3);
  const ticks = page.locator('[data-tick]');
  const count = await ticks.count();
  await expect.poll(() => ticks.count()).toBeGreaterThan(count);
  const times = await ticks.evaluateAll((nodes) =>
    nodes.map((n) => Number(n.getAttribute('data-tick'))),
  );
  for (let i = count - 2; i <= count; i++) expect(times[i]! - times[i - 1]!).toBeCloseTo(0.5, 3);
  await play.click();
  await trigger.click();
  await expect(bpm).toHaveValue('240');
  await expect(page.locator('.tempo-pulses button')).toHaveCount(4);
});

test('two browsers keep display and sound local while reopening at the saved tempo', async ({
  context,
  browser,
}) => {
  const { runtime, page } = await pageWithPlayback(context, practiceScore());
  const other = await browser.newContext({ locale: 'zh-CN' });
  try {
    const second = await pageWithPlayback(other, practiceScore(), runtime.memories);
    const peer = second.page;
    const speed = (p: typeof page) => p.getByRole('textbox', { name: '速度百分比' });
    const volume = (p: typeof page) => p.getByRole('slider', { name: '乐谱音量' });
    const visual = (p: typeof page) => p.getByRole('switch', { name: '视觉节拍' });
    await page.locator('.score-view').hover();
    await page.getByRole('button', { name: '横向' }).click();
    await page.getByLabel('谱面缩放').click();
    await page.getByRole('menuitemradio', { name: '150%', exact: true }).click();
    await page.getByRole('button', { name: '乐谱小地图' }).click();
    await page.locator('.tempo-trigger').click();
    await page.getByRole('button', { name: '75%' }).click();
    await volume(page).press('Home');
    await visual(page).click();
    await expect
      .poll(() => runtime.memories.get(firstId))
      .toEqual({ tempo: { rate: 0.75, bpm: null, accents: [0] } });
    await expect(visual(page)).toBeChecked();
    const refreshed = peer.waitForResponse('**/memory/*');
    second.runtime.emit('score-memory-changed', firstId, { clientId: 'other' });
    await refreshed;
    await peer.locator('.tempo-trigger').click();
    await expect(speed(peer)).toHaveValue('100');
    await volume(peer).press('ArrowLeft');
    await expect(volume(peer)).toHaveAttribute('aria-valuenow', '99');
    await peer.reload();
    await expect(peer.locator('.score-pages.vertical')).toBeVisible();
    await expect(peer.locator('.score-minimap')).toHaveCount(0);
    await expect(peer.getByLabel('谱面缩放')).not.toHaveText('150%');
    await peer.locator('.tempo-trigger').click();
    await expect(speed(peer)).toHaveValue('75');
    await expect(volume(peer)).toHaveAttribute('aria-valuenow', '99');
    await expect(visual(peer)).not.toBeChecked();
    await page.reload();
    await expect(page.locator('.score-pages.horizontal')).toBeVisible();
    await expect(page.locator('.score-minimap')).toBeVisible();
    await expect(page.getByLabel('谱面缩放')).toHaveText('150%');
    await page.locator('.tempo-trigger').click();
    await expect(volume(page)).toHaveAttribute('aria-valuenow', '0');
    await expect(visual(page)).toBeChecked();
  } finally {
    await other.close();
  }
});
