import { expect, test } from '@playwright/test';

import { mockManagement } from '../management.ts';

test('Beat This! and Piano Transcription downloads can be enabled and cancelled independently', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect(
    page.getByText(
      '当 Agent 能力不足时，可启用下面的模型来优化音频转谱的质量和效率，可以同时配置多个，Agent 会自动使用它们。',
      { exact: true },
    ),
  ).toBeVisible();
  const piano = page.getByRole('switch', {
    name: '启用 Piano Transcription (ByteDance) 模型',
  });
  const muscriptor = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  await expect(muscriptor).toHaveAccessibleDescription(/推荐/);
  const groups = page.locator('.settings-groups > .settings-group');
  const dettato = groups.nth(0);
  await expect(groups.nth(1)).toContainText('MuScriptor');
  await expect(dettato).toContainText('多乐器音频转写模型，音频采样率达到 40 kHz 时可识别鼓组。');
  await expect(dettato).toContainText('174 MiB');
  await expect(dettato).toContainText('许可：Apache-2.0');
  await expect(dettato.getByText('推荐', { exact: true })).toBeVisible();
  await expect(
    dettato.locator('a[href="https://huggingface.co/ossia-music/dettato-onnx"]'),
  ).toHaveCount(1);
  const autoTracks = dettato.getByRole('switch', { name: '启用 Dettato 模型' });
  await expect(autoTracks).toHaveAccessibleDescription(/推荐/);
  await expect(autoTracks).not.toBeChecked();
  await autoTracks.click();
  await expect(dettato.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '40');
  await expect(muscriptor).not.toBeChecked();
  await autoTracks.click();
  await expect(dettato.getByRole('progressbar')).toHaveCount(0);
  await expect(page.getByRole('heading', { name: '音频转写模型', level: 2 })).toBeVisible();
  await expect(page.getByRole('heading', { name: '辅助模型', level: 2 })).toBeVisible();
  await expect(groups.nth(2)).toContainText('Transkun');
  await expect(groups.nth(3)).toContainText('Piano Transcription (ByteDance)');
  await expect(groups.nth(4)).toContainText('Basic Pitch');
  await expect(groups.nth(5)).toContainText('ROSVOT');
  await expect(groups.nth(6)).toContainText('DuET');
  await expect(groups.nth(6).getByText('推荐', { exact: true })).toHaveCount(0);
  await expect(groups.nth(6)).toContainText(
    '钢琴 MIDI 转写模型，用于将钢琴 MIDI 转写为可读 MusicXML 乐谱。',
  );
  await expect(groups.nth(7)).toContainText('SCNet');
  await expect(groups.nth(8)).toContainText('Beat This!');
  await expect(groups.nth(8).getByText('推荐', { exact: true })).toHaveCount(0);
  await expect(groups.nth(8)).toContainText(
    '拍点检测模型，用于提升 Ossia 内置 MIDI 到可读 MusicXML 乐谱算法的转写效果。',
  );
  await expect(groups.nth(8)).toContainText('许可：MIT');
  await expect(groups.nth(3)).toContainText('钢琴独奏音频转写模型，用于将钢琴音频转写为 MIDI。');
  await expect(groups.nth(3)).toContainText('许可：CC BY 4.0');
  await expect(page.getByRole('link', { name: '在 GitHub 上查看钢琴转写项目' })).toHaveAttribute(
    'href',
    'https://github.com/bytedance/piano_transcription',
  );
  await expect(
    page.getByRole('link', { name: '查看模型来源: Piano Transcription (ByteDance)' }),
  ).toHaveAttribute('href', 'https://huggingface.co/ossia-music/piano-transcription-onnx');
  await expect(piano).not.toBeChecked();
  await piano.click();
  await expect(piano).toBeChecked();
  await expect(muscriptor).not.toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await expect(page.getByText('下载中…40%', { exact: true })).toBeVisible();
  await piano.click();
  await expect(piano).not.toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
  await piano.click();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await piano.click();
  const beat = page.getByRole('switch', { name: '启用 Beat This! 拍点检测模型' });
  await expect(beat).not.toBeChecked();
  await beat.click();
  await expect(beat).toBeChecked();
  await expect(piano).not.toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await beat.click();
  await expect(beat).not.toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
  const duet = page.getByRole('switch', { name: '启用 DuET 钢琴 MIDI 转写模型' });
  await expect(duet).not.toBeChecked();
  await duet.click();
  await expect(duet).toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toBeVisible();
  await duet.click();
  await expect(duet).not.toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveCount(0);
});

test('piano model displays installed status and download errors like MuScriptor', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_mobimml_piano_status'
        ? { ...(result as object), installed: true, error: '下载校验失败' }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const piano = page.locator('.settings-group').filter({
    has: page.getByRole('switch', { name: '启用 Piano Transcription (ByteDance) 模型' }),
  });
  await expect(piano.getByText('模型大小：147 MiB · 已下载', { exact: false })).toBeVisible();
  await expect(piano.getByText('已下载', { exact: true })).toHaveCount(0);
  await expect(piano.getByText('下载校验失败')).toHaveCount(0);
  await expect(
    page.getByText(
      'Piano Transcription (ByteDance)：下载校验失败 可在“设置 → 关于”切换下载源后重试。',
    ),
  ).toBeVisible();
});

test('audio models can be enabled independently and download automatically', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const enabled = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  const small = page.getByRole('switch', { name: 'Small FP32' });
  const medium = page.getByRole('switch', { name: 'Medium FP8', exact: true });
  await expect(small).toHaveCount(0);
  await enabled.click();
  await expect(page.getByText('许可：CC BY-NC 4.0', { exact: true })).toHaveCount(3);
  await expect(page.getByText(/^(Medium FP8|Medium FP16|Small FP32)$/)).toHaveText([
    'Medium FP8',
    'Medium FP16',
    'Small FP32',
  ]);
  await expect(medium).toHaveAccessibleDescription(/推荐/);
  await expect(page.getByRole('switch', { name: 'Medium FP16' })).not.toHaveAccessibleDescription(
    /推荐/,
  );
  await expect(
    page.getByRole('switch', { name: '启用 Transkun 钢琴转写模型' }),
  ).toHaveAccessibleDescription(/推荐/);
  await expect(page.getByText('推荐', { exact: true })).toHaveCount(4);
  await expect(
    page.getByRole('switch', { name: '启用 DuET 钢琴 MIDI 转写模型' }),
  ).not.toHaveAccessibleDescription(/推荐/);
  const bounds = await page.locator('#muscriptor-medium-fp8').evaluate((element) => {
    const text = element.getBoundingClientRect();
    const badge = element.nextElementSibling!.getBoundingClientRect();
    return Math.abs(text.top + text.height / 2 - (badge.top + badge.height / 2));
  });
  expect(bounds).toBeLessThan(1);
  await expect(medium).toBeChecked();
  await expect(small).not.toBeChecked();
  await small.click();
  await expect(small).toBeChecked();
  await expect(medium).toBeChecked();
  await expect(page.getByRole('progressbar', { name: '下载中…40%' })).toHaveCount(2);
  await expect(page.getByText('下载中…40%', { exact: true })).toHaveCount(2);
  await small.click();
  await expect(small).not.toBeChecked();
  await expect(medium).toBeChecked();
  await expect(page.getByRole('progressbar')).toHaveCount(1);
  await enabled.click();
  await expect(small).toHaveCount(0);
  await enabled.click();
  await expect(medium).not.toBeChecked();
  await expect(small).not.toBeChecked();
  await page.setViewportSize({ width: 650, height: 720 });
  await expect
    .poll(() =>
      page
        .locator('.settings-list')
        .evaluateAll((lists) => lists.every((el) => el.scrollWidth <= el.clientWidth)),
    )
    .toBe(true);
});

test('model recommendations follow backend status', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    const bridge = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      }
    ).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      if (command === 'management_dettato_status') {
        return { ...(result as object), recommended: false };
      }
      if (command === 'management_beat_this_status') {
        return { ...(result as object), recommended: true };
      }
      if (command === 'management_muscriptor_status') {
        const status = result as { models: { model: string; recommended: boolean }[] };
        return {
          ...status,
          models: status.models.map((model) => ({
            ...model,
            recommended: model.model === 'small-fp32',
          })),
        };
      }
      return result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.getByRole('switch', { name: '启用 MuScriptor 模型' }).click();
  await expect(
    page.getByRole('switch', { name: '启用 Dettato 模型' }),
  ).not.toHaveAccessibleDescription(/推荐/);
  await expect(page.getByRole('switch', { name: 'Small FP32' })).toHaveAccessibleDescription(
    /推荐/,
  );
  await expect(page.getByRole('switch', { name: 'Medium FP8' })).not.toHaveAccessibleDescription(
    /推荐/,
  );
  await expect(
    page.getByRole('switch', { name: '启用 Beat This! 拍点检测模型' }),
  ).toHaveAccessibleDescription(/推荐/);
  await expect(page.getByText('推荐', { exact: true })).toHaveCount(4);
});

test('audio model description follows platform support and service state', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const community = page.getByText(
    '以下模型由社区提供，请在下载和使用前查看所选模型的许可及使用条件。',
  );
  const enabled = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  await expect(community).toHaveCount(0);
  await enabled.click();
  await expect(community).toBeVisible();
  await enabled.click();
  await expect(community).toHaveCount(0);
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_muscriptor_status'
        ? { ...(result as object), supported: false }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect(page.getByText('此模型仅支持 Apple Silicon Mac 和 Windows x64。')).toBeVisible();
  await expect(community).toHaveCount(0);
  await expect(
    page.getByText('多乐器音频转写模型，用于将音频转写为 MIDI，采用 CC BY-NC 4.0 非商用许可。', {
      exact: false,
    }),
  ).toBeVisible();
});

for (const model of [
  {
    page: '音频转谱',
    name: '启用 Beat This! 拍点检测模型',
    command: 'management_beat_this_status',
  },
  {
    page: '音频转谱',
    name: '启用 Piano Transcription (ByteDance) 模型',
    command: 'management_mobimml_piano_status',
  },
  {
    page: '音频转谱',
    name: '启用 Dettato 模型',
    command: 'management_dettato_status',
  },
  {
    page: '音频转谱',
    name: '启用 DuET 钢琴 MIDI 转写模型',
    command: 'management_duet_status',
  },
  {
    page: '乐谱识别',
    name: '启用 Real-ESRGAN 图片高清化模型',
    command: 'management_realesrgan_status',
  },
] as const) {
  test(`${model.name} keeps its state while refreshing after navigation`, async ({ page }) => {
    await mockManagement(page);
    await page.goto('/main.html');
    await page.evaluate((command) => {
      type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
      const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
      const original = bridge.invoke;
      let held = true;
      let pending = false;
      let enabled = true;
      let release: (() => void) | undefined;
      Object.assign(window, {
        holdModel: () => {
          held = true;
        },
        modelHeld: () => pending,
        releaseModel: () => {
          held = false;
          release?.();
        },
        changeModel: () => {
          enabled = false;
        },
      });
      bridge.invoke = async (name, args) => {
        if (name !== command) return original(name, args);
        if (held) {
          pending = true;
          await new Promise<void>((resolve) => {
            release = resolve;
          });
          pending = false;
        }
        const result = (await original(name, args)) as { models?: Array<object> };
        return {
          ...result,
          enabled,
          installed: true,
          models: result.models?.map((item) => ({ ...item, enabled: true })),
        };
      };
    }, model.command);
    const control = page.getByRole('switch', { name: model.name, exact: true });
    await page.getByRole('button', { name: model.page, exact: true }).click();
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { modelHeld: () => boolean }).modelHeld()),
      )
      .toBe(true);
    await expect(control).toHaveCount(0);
    await page.evaluate(() => (window as unknown as { releaseModel: () => void }).releaseModel());
    await expect(control).toBeChecked();
    if (model.command === 'management_realesrgan_status')
      await expect(page.getByRole('switch', { name: 'x2 FP32', exact: true })).toBeChecked();
    await page.getByRole('button', { name: '常规', exact: true }).click();
    await page.evaluate(() => {
      (window as unknown as { holdModel: () => void }).holdModel();
      (window as unknown as { changeModel: () => void }).changeModel();
    });
    await page.getByRole('button', { name: model.page, exact: true }).click();
    await expect
      .poll(() =>
        page.evaluate(() => (window as unknown as { modelHeld: () => boolean }).modelHeld()),
      )
      .toBe(true);
    await expect(control).toBeChecked();
    if (model.command === 'management_realesrgan_status')
      await expect(page.getByRole('switch', { name: 'x2 FP32', exact: true })).toBeChecked();
    await page.evaluate(() => (window as unknown as { releaseModel: () => void }).releaseModel());
    await expect(control).not.toBeChecked();
  });
}

test('Copisteria keeps its state while refreshing after navigation', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    let held = true;
    let pending = false;
    let release: (() => void) | undefined;
    let enabled = true;
    Object.assign(window, {
      holdCopisteria: () => {
        held = true;
      },
      copisteriaHeld: () => pending,
      releaseCopisteria: () => {
        held = false;
        release?.();
      },
      changeCopisteria: () => {
        enabled = false;
      },
    });
    bridge.invoke = async (command, args) => {
      if (command !== 'management_copisteria_status') return original(command, args);
      if (held) {
        pending = true;
        await new Promise<void>((resolve) => {
          release = resolve;
        });
        pending = false;
      }
      return { ...((await original(command, args)) as object), enabled, installed: true };
    };
  });
  const switchControl = page.getByRole('switch', { name: '启用 Copisteria 模型' });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as Window & { copisteriaHeld: () => boolean }).copisteriaHeld(),
      ),
    )
    .toBe(true);
  await expect(switchControl).toHaveCount(0);
  await page.evaluate(() =>
    (window as unknown as Window & { releaseCopisteria: () => void }).releaseCopisteria(),
  );
  await expect(switchControl).toBeChecked();
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() => {
    (window as unknown as Window & { holdCopisteria: () => void }).holdCopisteria();
    (window as unknown as Window & { changeCopisteria: () => void }).changeCopisteria();
  });
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as unknown as Window & { copisteriaHeld: () => boolean }).copisteriaHeld(),
      ),
    )
    .toBe(true);
  await expect(switchControl).toBeChecked();
  await page.evaluate(() =>
    (window as unknown as Window & { releaseCopisteria: () => void }).releaseCopisteria(),
  );
  await expect(switchControl).not.toBeChecked();
});

test('background checks leave room for other IPC and skip queued reads on a hidden panel', async ({
  page,
}) => {
  await mockManagement(page);
  await page.clock.install();
  await page.goto('/main.html');
  const requests: string[] = [];
  await page.exposeFunction('recordRead', (command: string) => requests.push(command));
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const host = window as Window & {
      __TAURI_INTERNALS__?: Bridge;
      recordRead?: (command: string) => Promise<void>;
      releaseReads?: () => void;
    };
    const bridge = host.__TAURI_INTERNALS__!;
    const invoke = bridge.invoke;
    const held = new Promise<void>((resolve) => {
      host.releaseReads = resolve;
    });
    bridge.invoke = async (command, args) => {
      if (command === 'management_status') await host.recordRead?.(command);
      if (command.endsWith('_status') && command !== 'management_status') {
        await host.recordRead?.(command);
        await held;
      }
      return invoke(command, args);
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.clock.fastForward(2500);
  await expect.poll(() => requests.includes('management_status')).toBe(true);
  const audio = () =>
    requests.filter((name) =>
      [
        'management_muscriptor_status',
        'management_mobimml_piano_status',
        'management_dettato_status',
        'management_scnet_status',
        'management_transkun_status',
        'management_basic_pitch_status',
        'management_rosvot_status',
        'management_duet_status',
        'management_beat_this_status',
      ].includes(name),
    );
  expect(audio()).toHaveLength(3);
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await page.evaluate(() => (window as Window & { releaseReads?: () => void }).releaseReads?.());
  await expect(page.getByRole('switch', { name: '启用 Copisteria 模型' })).toBeVisible();
  expect(audio()).toHaveLength(3);
});

test('slow model checks survive polling and panel switches without duplicate requests', async ({
  page,
}) => {
  await mockManagement(page);
  await page.clock.install();
  await page.goto('/main.html');
  await page.evaluate(() =>
    (window as Window & { holdMuscriptorStatus?: () => void }).holdMuscriptorStatus?.(),
  );
  const audio = page.getByRole('button', { name: '音频转谱', exact: true });
  const muscriptor = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  await audio.click();
  await expect(page.getByRole('switch', { name: '启用 Beat This! 拍点检测模型' })).toBeVisible();
  await page.clock.fastForward(2500);
  await expect(muscriptor).toHaveCount(0);
  await page.getByRole('button', { name: '乐谱识别', exact: true }).click();
  await expect(page.getByRole('switch', { name: '启用 Copisteria 模型' })).toBeVisible();
  await audio.click();
  await expect(muscriptor).toHaveCount(0);
  await page.evaluate(() =>
    (window as Window & { releaseMuscriptorStatus?: () => boolean }).releaseMuscriptorStatus?.(),
  );
  await expect(muscriptor).toBeVisible();
});

test('audio settings keep their state while refreshing after navigation', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() =>
    (window as Window & { holdMuscriptorStatus?: () => void }).holdMuscriptorStatus?.(),
  );
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { muscriptorStatusHeld?: () => boolean }).muscriptorStatusHeld?.(),
      ),
    )
    .toBe(true);
  const enabled = page.getByRole('switch', { name: '启用 MuScriptor 模型' });
  await expect(enabled).toHaveCount(0);
  await page.evaluate(() =>
    (window as Window & { releaseMuscriptorStatus?: () => boolean }).releaseMuscriptorStatus?.(),
  );
  await enabled.click();
  await expect(enabled).toBeChecked();
  await expect(page.getByRole('switch', { name: 'Medium FP8' })).toBeChecked();
  await page.getByRole('button', { name: '常规', exact: true }).click();
  await page.evaluate(() =>
    (window as Window & { holdMuscriptorStatus?: () => void }).holdMuscriptorStatus?.(),
  );
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { muscriptorStatusHeld?: () => boolean }).muscriptorStatusHeld?.(),
      ),
    )
    .toBe(true);
  await expect(enabled).toBeChecked();
  await expect(page.getByRole('switch', { name: 'Medium FP8' })).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { releaseMuscriptorStatus?: () => boolean }).releaseMuscriptorStatus?.(),
  );
  await expect(enabled).toBeChecked();
});

test('an older model status response does not undo a model switch', async ({ page }) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  await page.getByRole('switch', { name: '启用 MuScriptor 模型' }).click();
  const model = page.getByRole('switch', { name: 'Small FP32' });
  await page.evaluate(() =>
    (window as Window & { holdMuscriptorStatus?: () => void }).holdMuscriptorStatus?.(),
  );
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window as Window & { muscriptorStatusHeld?: () => boolean }).muscriptorStatusHeld?.(),
      ),
    )
    .toBe(true);
  await model.click();
  await expect(model).toBeChecked();
  await page.evaluate(() =>
    (window as Window & { releaseMuscriptorStatus?: () => boolean }).releaseMuscriptorStatus?.(),
  );
  await expect(model).toBeChecked();
});

test('dependency descriptions use the returned translation key and follow language changes', async ({
  page,
}) => {
  await mockManagement(page);
  await page.goto('/main.html');
  await page.evaluate(() => {
    type Bridge = { invoke: (command: string, args?: unknown) => Promise<unknown> };
    const bridge = (window as unknown as { __TAURI_INTERNALS__: Bridge }).__TAURI_INTERNALS__;
    const original = bridge.invoke;
    bridge.invoke = async (command, args) => {
      const result = await original(command, args);
      return command === 'management_beat_this_status'
        ? { ...(result as object), descriptionKey: 'mobimmlPianoDescription' }
        : result;
    };
  });
  await page.getByRole('button', { name: '音频转谱', exact: true }).click();
  const row = page
    .getByRole('switch', { name: '启用 Beat This! 拍点检测模型' })
    .locator('xpath=../..');
  await expect(row).toContainText('钢琴独奏音频转写模型，用于将钢琴音频转写为 MIDI。');
  await page.evaluate(() =>
    (window as Window & { emitLanguage?: (language: string) => void }).emitLanguage?.('en-US'),
  );
  const englishRow = page
    .getByRole('switch', { name: 'Enable Beat This! beat detection model' })
    .locator('xpath=../..');
  await expect(englishRow).toContainText(
    'A solo piano audio transcription model that converts piano audio to MIDI.',
  );
});
