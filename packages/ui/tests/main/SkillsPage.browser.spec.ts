import { readFileSync } from 'node:fs';

import { expect, test } from '@playwright/test';

import { openSkills } from './skills-fixture.ts';

test('renders group and skill order from the index', async ({ page }) => {
  await openSkills(page, true);
  await expect(page.locator('.skills-group > h2')).toHaveText([
    '导出',
    '教学',
    '创作',
    '转谱与分谱',
    '改编',
    '学习',
    '扒谱',
    '找谱与导入',
  ]);
  await expect(page.locator('.skills-example-button').first()).toContainText('export-svg');
});

test('shows the audio model requirement and opens the transcription example', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const group = page
    .locator('.skills-group')
    .filter({ has: page.getByRole('heading', { name: '扒谱' }) });
  await expect(group).toContainText(
    '从音频扒谱需开启「音频转谱」模型服务。根据画面扒谱需 Agent 支持视频分析。',
  );
  await group.getByRole('button', { name: '音频转谱 技能描述' }).click();
  const demo = page.getByRole('dialog', { name: /音频转谱案例演示/ });
  await expect(demo).toContainText('The Farewell.wav');
});

test('opens the demonstration directly and returns focus to the skill', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const skill = page.getByRole('button', { name: '查找公开乐谱 技能描述' });
  await skill.hover();
  await expect(skill.locator('..').getByRole('button', { name: '演示', exact: true })).toHaveCount(
    0,
  );
  await skill.focus();
  await page.keyboard.press('Enter');
  const demo = page.getByRole('dialog', { name: /查找公开乐谱案例演示/ });
  await expect(demo.getByRole('heading')).toBeFocused();
  await expect(demo.getByRole('button', { name: '关闭' })).toHaveCSS(
    'background-color',
    'rgba(0, 0, 0, 0)',
  );
  await page.keyboard.press('Escape');
  await expect(demo).not.toBeVisible();
  await expect(skill).toBeFocused();
});

test('editing an unchanged built-in translation preserves the installed instructions', async ({
  page,
}) => {
  await openSkills(page);
  await page
    .getByRole('button', { name: '查找公开乐谱 技能描述' })
    .locator('..')
    .getByRole('button', { name: '添加' })
    .click();
  const original = readFileSync(
    new URL('../../../ossia-backend/resources/skills/create-score/SKILL.md', import.meta.url),
    'utf8',
  );
  const originalBody = original.replace(/^---\r?\n[\s\S]*?\r?\n---\r?\n(?:\r?\n)?/, '');
  await page.evaluate(async (body) => {
    const internals = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args?: unknown) => Promise<unknown> };
      }
    ).__TAURI_INTERNALS__;
    await internals.invoke('management_skills_change', {
      change: {
        action: 'update-managed',
        name: 'create-score',
        description: 'Built-in description',
        body,
      },
    });
    window.dispatchEvent(new Event('focus'));
  }, originalBody);
  await page.getByRole('button', { name: '我的技能', exact: true }).click();
  const mine = page.getByRole('dialog', { name: '我的技能' });
  await mine.getByRole('button', { name: '查找公开乐谱 技能描述' }).click();
  const editor = page.getByRole('dialog', { name: '编辑技能' });
  await expect(editor.getByLabel('内容')).toHaveValue(/查找公开乐谱/);
  await expect(editor.getByLabel('描述')).toHaveValue('技能描述');
  await editor.getByRole('button', { name: '保存', exact: true }).click();
  await expect(editor).not.toBeVisible();
  const saved = await page.evaluate(async () => {
    const internals = (
      window as unknown as {
        __TAURI_INTERNALS__: {
          invoke: (
            command: string,
          ) => Promise<{ builtin: { content: string; description: string }[] }>;
        };
      }
    ).__TAURI_INTERNALS__;
    return (await internals.invoke('management_skills_state')).builtin[0];
  });
  expect(saved?.content).toContain(originalBody);
  expect(saved?.description).toBe('Built-in description');
});

test('demonstrates, adds and removes built-in skills in my skills', async ({ page }) => {
  await openSkills(page);
  const prompt = page.getByRole('button', { name: '查找公开乐谱 技能描述' });
  await expect(prompt).toBeVisible();
  await page.getByRole('button', { name: '改编', exact: true }).click();
  await expect(page.getByRole('heading', { name: '改编', exact: true })).toBeVisible();
  await page.waitForTimeout(800);
  await page.locator('.page-content').evaluate((container) => {
    container.scrollTop = 0;
  });
  await page.locator('.page-content').evaluate((container) => {
    container.dispatchEvent(new WheelEvent('wheel'));
    container.scrollTop = container.scrollHeight;
  });
  await expect(page.getByRole('button', { name: '导出', exact: true })).toHaveAttribute(
    'aria-current',
    'location',
  );
  await prompt.click();
  const dialog = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  await expect(dialog).toBeVisible();
  await expect(page.locator('.skills-form-dialog')).not.toHaveAttribute('open', '');
  await expect(page.locator('dialog[open]')).toHaveCount(1);
  await expect(dialog.locator('.skills-demo-browser')).toHaveCount(0);
  const input = dialog.locator('.skills-demo-input');
  await expect.poll(() => input.locator('.skills-demo-input-text').textContent()).not.toBe('');
  const inputBox = await input.boundingBox();
  const textBox = await input.locator('.skills-demo-input-text').boundingBox();
  expect(textBox!.y - inputBox!.y).toBeLessThan(20);
  const sendBox = await input.getByRole('button', { name: '发送' }).boundingBox();
  const arrowBox = await input.getByRole('button', { name: '发送' }).locator('svg').boundingBox();
  expect(arrowBox!.x + arrowBox!.width / 2).toBeCloseTo(sendBox!.x + sendBox!.width / 2, 0);
  expect(arrowBox!.y + arrowBox!.height / 2).toBeCloseTo(sendBox!.y + sendBox!.height / 2, 0);
  await dialog.getByRole('button', { name: '跳过' }).click();
  await expect(dialog.locator('.skills-demo-browser-empty')).toHaveCount(0);
  const replyBox = await dialog.locator('.skills-demo-reply').first().boundingBox();
  const messagesBox = await dialog.locator('.skills-demo-messages').boundingBox();
  expect(replyBox!.x).toBeCloseTo(messagesBox!.x, 0);
  await expect(dialog.getByRole('img', { name: '成品乐谱' })).toBeVisible();
  await expect
    .poll(() =>
      dialog
        .getByRole('img', { name: '成品乐谱' })
        .evaluate((img: HTMLImageElement) => img.naturalWidth),
    )
    .toBeGreaterThan(0);
  await page.keyboard.press('Escape');
  await expect(dialog).not.toBeVisible();
  await expect(prompt).toBeFocused();
  await prompt.locator('..').getByRole('button', { name: '添加' }).click();
  await prompt.hover();
  await expect(prompt.locator('..').getByText('已添加')).toBeVisible();
  await expect(page.getByText('已添加至我的技能。')).toBeVisible();
  await page.getByRole('button', { name: '我的技能', exact: true }).click();
  const mine = page.getByRole('dialog', { name: '我的技能' });
  await expect(
    mine.getByText('Agent 会自动使用这里的技能。你也可以让 Agent 创建、修改、删除、启停技能。'),
  ).toBeVisible();
  await expect(mine.getByText('查找公开乐谱', { exact: true })).toBeVisible();
  await expect(mine.getByText('技能描述')).toBeVisible();
  const builtinToggle = mine.getByRole('switch', { name: '查找公开乐谱' });
  await expect(mine.getByRole('button', { name: '删除技能 查找公开乐谱' })).toHaveCSS(
    'border-top-width',
    '0px',
  );
  await builtinToggle.click();
  await expect(builtinToggle).toHaveAttribute('aria-checked', 'false');
  await mine.getByRole('button', { name: '查找公开乐谱 技能描述' }).click();
  const editBuiltin = page.getByRole('dialog', { name: '编辑技能' });
  await expect(editBuiltin.getByText('可以让 Agent 替你总结、修改、优化技能。')).toBeVisible();
  await expect(editBuiltin.getByLabel('技能名称')).toHaveValue('查找公开乐谱');
  await expect(editBuiltin.getByLabel('内容')).toHaveValue('Built-in instructions');
  const mineWidth = await mine.evaluate((node) => node.clientWidth);
  expect(await editBuiltin.evaluate((node) => node.clientWidth)).toBeGreaterThan(mineWidth);
  await expect
    .poll(() =>
      editBuiltin.evaluate((node) => getComputedStyle(node, '::backdrop').backgroundColor),
    )
    .toBe('rgba(0, 0, 0, 0.44)');
  await editBuiltin.getByLabel('技能名称').fill('我的创建技能');
  await editBuiltin.getByLabel('描述').fill('自定义内置描述');
  await editBuiltin.getByLabel('内容').fill('Updated built-in instructions');
  await editBuiltin.getByRole('button', { name: '保存', exact: true }).click();
  await expect(editBuiltin).not.toBeVisible();
  await expect(mine.getByText('自定义内置描述')).toBeVisible();
  const renamedToggle = mine.getByRole('switch', { name: '我的创建技能' });
  await expect(renamedToggle).toHaveAttribute('aria-checked', 'false');
  await renamedToggle.click();
  await expect(renamedToggle).toHaveAttribute('aria-checked', 'true');
  await mine.getByRole('button', { name: '删除技能 我的创建技能' }).click();
  await mine.getByRole('button', { name: '确认删除 我的创建技能' }).click();
  await expect(mine.getByText('可以让 Agent 添加技能到此处。')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(prompt.locator('..').getByRole('button', { name: '添加' })).toBeVisible();
});

test('category navigation and actions stick while headings scroll', async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await openSkills(page);
  const container = page.locator('.page-content');
  const toolbar = page.locator('.skills-toolbar');
  const heading = page.getByRole('heading', { name: '找谱与导入', exact: true });
  const navButton = page.getByRole('button', { name: '找谱与导入', exact: true });
  const [initialBar, initialTab] = await Promise.all([
    toolbar.boundingBox(),
    navButton.boundingBox(),
  ]);
  expect(
    Math.abs(initialBar!.y + initialBar!.height - initialTab!.y - initialTab!.height),
  ).toBeLessThan(2);
  await container.evaluate((element) => {
    element.scrollTop = 250;
  });
  const [box, bar, title] = await Promise.all([
    container.boundingBox(),
    toolbar.boundingBox(),
    heading.boundingBox(),
  ]);
  expect(Math.abs(bar!.y - box!.y)).toBeLessThan(2);
  expect(title!.y).toBeLessThan(bar!.y);
  await expect(page.getByRole('button', { name: '我的技能', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: '自定义技能' })).toHaveCount(0);
});

test('overflowing categories stay scrollable and keyboard accessible', async ({ page }) => {
  await page.setViewportSize({ width: 600, height: 560 });
  await openSkills(page);
  await page.evaluate(() =>
    (window as unknown as { emitLanguage: (language: string) => void }).emitLanguage('en-US'),
  );
  const categories = page.locator('.skills-categories');
  await expect
    .poll(() => categories.evaluate((element) => element.scrollWidth - element.clientWidth))
    .toBeGreaterThan(0);
  await expect(categories).toHaveCSS('scrollbar-width', 'none');
  await categories.hover();
  await page.mouse.wheel(500, 0);
  await expect.poll(() => categories.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  const last = categories.getByRole('button', { name: 'Export', exact: true });
  await last.focus();
  await expect(last).toBeInViewport();
  await page.keyboard.press('Enter');
  await expect(last).toHaveAttribute('aria-current', 'location');
});

test('keeps the active category visible when the page scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  await page.evaluate(() =>
    (window as unknown as { emitLanguage: (language: string) => void }).emitLanguage('en-US'),
  );
  const content = page.locator('.page-content');
  const nav = page.locator('.skills-categories');
  await content.evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  const active = nav.getByRole('button', { name: 'Export', exact: true });
  await expect(active).toHaveAttribute('aria-current', 'location');
  await expect
    .poll(async () => {
      const [container, button] = await Promise.all([nav.boundingBox(), active.boundingBox()]);
      return (
        button!.x >= container!.x - 1 &&
        button!.x + button!.width <= container!.x + container!.width + 1
      );
    })
    .toBe(true);
  await expect
    .poll(() =>
      content.evaluate(
        (element) => element.scrollHeight - element.clientHeight - element.scrollTop,
      ),
    )
    .toBeLessThan(2);
  await content.evaluate((element) => {
    element.scrollTop = 0;
  });
  const first = nav.getByRole('button', { name: 'Find and import', exact: true });
  await expect(first).toHaveAttribute('aria-current', 'location');
  await expect.poll(() => nav.evaluate((element) => element.scrollLeft)).toBeLessThan(2);
});

test('clicking a category keeps it active during smooth scrolling', async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await openSkills(page);
  await page.evaluate(() => {
    const nav = document.querySelector('.skills-categories')!;
    const changes: string[] = [];
    (window as unknown as { categoryChanges: string[] }).categoryChanges = changes;
    new MutationObserver(() => {
      const active = nav.querySelector('[aria-current]');
      if (active) changes.push(active.textContent!.trim());
    }).observe(nav, { subtree: true, attributes: true, attributeFilter: ['aria-current'] });
  });
  await page.getByRole('button', { name: '学习', exact: true }).click();
  await expect(page.getByRole('button', { name: '学习', exact: true })).toHaveAttribute(
    'aria-current',
    'location',
  );
  await page.waitForTimeout(900);
  const changes = await page.evaluate(
    () => (window as unknown as { categoryChanges: string[] }).categoryChanges,
  );
  expect(changes.every((category) => category === '学习')).toBe(true);
  for (const category of ['改编', '转谱与分谱', '创作', '教学', '导出', '找谱与导入']) {
    const tab = page.getByRole('button', { name: category, exact: true });
    await tab.click();
    await page.waitForTimeout(700);
    await expect(tab).toHaveAttribute('aria-current', 'location');
  }
});

test('agent-created skill can be edited, disabled and deleted', async ({ page }) => {
  await openSkills(page);
  await page.evaluate(async () => {
    const internals = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args: unknown) => Promise<unknown> };
      }
    ).__TAURI_INTERNALS__;
    await internals.invoke('management_skills_change', {
      change: {
        action: 'create-managed',
        title: '我的技能',
        description: 'A test skill',
        body: 'Instructions',
      },
    });
    window.dispatchEvent(new Event('focus'));
  });
  await page.getByRole('button', { name: '我的技能', exact: true }).click();
  const mine = page.getByRole('dialog', { name: '我的技能' });
  await expect(mine.getByText('我的技能', { exact: true }).last()).toBeVisible();
  await page.keyboard.press('Escape');
  await page
    .getByRole('button', { name: '查找公开乐谱 技能描述' })
    .locator('..')
    .getByRole('button', { name: '添加' })
    .click();
  await page.getByRole('button', { name: '我的技能', exact: true }).click();
  await expect(
    page.getByRole('dialog', { name: '我的技能' }).locator('.skills-list li').first(),
  ).toContainText('我的技能');
  const toggle = page.getByRole('switch', { name: '我的技能' });
  await expect(toggle).toHaveAttribute('aria-checked', 'true');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await mine.getByRole('button', { name: '我的技能 A test skill' }).click();
  const edit = page.getByRole('dialog', { name: '编辑技能' });
  await expect(edit.getByLabel('内容')).toHaveValue('Instructions');
  await edit.getByLabel('描述').fill('Updated description');
  await edit.getByRole('button', { name: '保存', exact: true }).click();
  await expect(edit).not.toBeVisible();
  await expect(page.getByText('Updated description')).toBeVisible();
  await expect(toggle).toHaveAttribute('aria-checked', 'false');
  await page.getByRole('button', { name: '删除技能 我的技能' }).click();
  await page.getByRole('button', { name: '确认删除 我的技能' }).click();
  await expect(toggle).toHaveCount(0);
});

test('refreshes external skill changes without overwriting an open form', async ({ page }) => {
  await openSkills(page);
  await page
    .getByRole('button', { name: '查找公开乐谱 技能描述' })
    .locator('..')
    .getByRole('button', { name: '添加' })
    .click();
  await page.getByRole('button', { name: '我的技能', exact: true }).click();
  await page
    .getByRole('dialog', { name: '我的技能' })
    .getByRole('button', { name: '查找公开乐谱 技能描述' })
    .click();
  const form = page.getByRole('dialog', { name: '编辑技能' });
  await form.getByLabel('技能名称').fill('未保存的名称');
  await form.getByLabel('内容').fill('未保存的内容');
  await page.evaluate(async () => {
    const internals = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, args: unknown) => Promise<unknown> };
      }
    ).__TAURI_INTERNALS__;
    await internals.invoke('management_skills_change', {
      change: { action: 'add', name: 'import-image' },
    });
    window.dispatchEvent(new Event('focus'));
  });
  await expect(page.getByText('已添加', { exact: true })).toHaveCount(2);
  await expect(form.getByLabel('技能名称')).toHaveValue('未保存的名称');
  await expect(form.getByLabel('内容')).toHaveValue('未保存的内容');
});

test('empty my skills offers agent guidance without a custom skill form', async ({ page }) => {
  await openSkills(page);
  await expect(page.getByRole('button', { name: '自定义技能' })).toHaveCount(0);
  await page.getByRole('button', { name: '我的技能', exact: true }).click();
  const mine = page.getByRole('dialog', { name: '我的技能' });
  await expect(
    mine.getByText('Agent 会自动使用这里的技能。你也可以让 Agent 创建、修改、删除、启停技能。'),
  ).toHaveCount(0);
  await expect(mine.getByText('可以让 Agent 添加技能到此处。')).toBeVisible();
  await expect(mine.getByRole('button', { name: '自定义技能' })).toHaveCount(0);
});

test('my skills keeps its heading visible while the list scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 860, height: 560 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const addButtons = page.getByRole('button', { name: '添加', exact: true });
  for (let i = 0; i < 8; i++) await addButtons.first().click();
  await page.getByRole('button', { name: '我的技能', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '我的技能' });
  const heading = dialog.getByRole('heading', { name: '我的技能' });
  const content = dialog.locator('.dialog-content');
  const box = (await dialog.boundingBox())!;
  expect(box.height).toBeLessThan(560 - 48);
  const before = await heading.boundingBox();
  await content.evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect.poll(() => content.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  const after = await heading.boundingBox();
  expect(Math.abs(after!.y - before!.y)).toBeLessThan(1);
  await expect(dialog.getByRole('button', { name: '关闭' })).toBeVisible();
});

test('reduced motion shows the final example immediately', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openSkills(page);
  const row = page.getByRole('button', { name: '查找公开乐谱 技能描述' }).locator('..');
  await row.locator('.skills-example-button').click();
  const dialog = page.getByRole('dialog', { name: /案例演示（基于真实案例简化）/ });
  await expect(dialog.getByRole('img', { name: '成品乐谱' })).toBeVisible();
  await expect(dialog.getByText('已创建乐谱并检查谱面。')).toBeVisible();
  await expect(dialog.locator('.skills-demo-user')).toHaveCount(2);
  await expect(dialog.locator('.skills-demo-reply')).toHaveCount(2);
  await expect(dialog.getByText(/确认是 K.1a/)).toBeVisible();
  const messages = dialog.locator('.skills-demo-messages');
  await expect
    .poll(() =>
      messages.evaluate((node) => node.scrollTop + node.clientHeight >= node.scrollHeight - 1),
    )
    .toBe(true);
  await dialog.getByRole('button', { name: '上一轮' }).click();
  await expect(dialog.locator('.skills-demo-reply')).toHaveCount(1);
  await dialog.getByRole('button', { name: '下一轮' }).click();
  await expect(dialog.locator('.skills-demo-reply')).toHaveCount(2);
});

test('removes a disabled built-in skill from the list and allows adding it again', async ({
  page,
}) => {
  await openSkills(page);
  const row = page.getByRole('button', { name: '查找公开乐谱 技能描述' }).locator('..');
  const add = row.getByRole('button', { name: '添加', exact: true });
  await add.click();

  const mySkills = page.getByRole('button', { name: '我的技能', exact: true });
  const mine = page.getByRole('dialog', { name: '我的技能' });
  await mySkills.click();
  await mine.getByRole('switch', { name: '查找公开乐谱' }).click();
  await expect(mine.getByRole('switch', { name: '查找公开乐谱' })).toHaveAttribute(
    'aria-checked',
    'false',
  );
  await mine.getByRole('button', { name: '关闭' }).click();

  const remove = row.getByRole('button', { name: '已添加, 取消添加 查找公开乐谱', exact: true });
  const added = remove.getByText('已添加');
  const action = remove.getByText('取消添加');
  await expect(added).toBeVisible();
  await expect(action).toBeHidden();
  const beforeHover = await remove.boundingBox();
  await remove.hover();
  await expect(added).toBeHidden();
  await expect(action).toBeVisible();
  await expect(action).toHaveCSS(
    'color',
    await added.evaluate((node) => getComputedStyle(node).color),
  );
  await expect(remove).toHaveCSS('border-top-width', '0px');
  await expect(remove).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  expect(await remove.boundingBox()).toEqual(beforeHover);
  await row.locator('.skills-example-button').hover();
  await expect(added).toBeVisible();
  await row.locator('.skills-example-button').focus();
  await page.keyboard.press('Tab');
  await expect(remove).toBeFocused();
  await expect(action).toBeVisible();
  await remove.click();
  await expect(add).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await mySkills.click();
  await expect(mine.getByRole('switch', { name: '查找公开乐谱' })).toHaveCount(0);
  await mine.getByRole('button', { name: '关闭' }).click();
  await add.click();
  await expect(remove).toBeVisible();
});
