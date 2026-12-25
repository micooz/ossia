import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { test } from 'vite-plus/test';

import { runGit } from '../../../scripts/release/git.mjs';
import { installationNotes } from '../../../scripts/release/install-notes.mjs';
import {
  CHINESE_MARKER,
  INTERNAL_ONLY_MARKER,
  releaseNotes,
  splitBilingualNotes,
} from '../../../scripts/release/notes.mjs';

const english =
  '## New features\n\n- Copy scores\n  between libraries.\n\n## Bug fixes\n\n- Fix a crash.';
const chinese = '## 新功能\n\n- 支持跨乐谱库复制乐谱。\n\n## 错误修复\n\n- 修复崩溃。';
const body = [english, CHINESE_MARKER, chinese].join('\n\n');

test('bilingual notes support optional categories, wrapped bullets and CRLF', () => {
  assert.deepEqual(splitBilingualNotes(body.replaceAll('\n', '\r\n')), [english, chinese]);
  assert.deepEqual(splitBilingualNotes(`## Improvements\n- x\n${CHINESE_MARKER}\n## 改进\n- y`), [
    '## Improvements\n- x',
    '## 改进\n- y',
  ]);
});

test('important changes precede features in both languages', () => {
  const en = '## Important changes\n\n- macOS 15+';
  const zh = '## 重要变化\n\n- macOS 15 及以上版本';
  const sections = [en + '\n\n' + english, zh + '\n\n' + chinese];
  assert.deepEqual(splitBilingualNotes(sections.join('\n\n' + CHINESE_MARKER + '\n\n')), sections);
  assert.throws(() => splitBilingualNotes(en + '\n\n' + body), /categories/);
  assert.throws(() => splitBilingualNotes(body + '\n\n' + zh), /headings/);
});

test('reject incomplete, duplicated or inconsistent notes and embedded installation sections', () => {
  for (const invalid of [
    '',
    english,
    `${english}\n${CHINESE_MARKER}`,
    `${body}\n${CHINESE_MARKER}`,
    body.replace(CHINESE_MARKER, `inline ${CHINESE_MARKER}`),
    body.replace('新功能', '改进'),
    body.replace('New features', 'Features'),
    body.replace('Bug fixes', 'New features'),
    body.replace(english, '## Bug fixes\n- x\n## New features\n- y'),
    body.replace('- Fix a crash.', ''),
    body.replace('- Fix a crash.', '- '),
    body.replace('## 新功能', '# 新功能'),
    `${body}\n### 安装说明\n- x`,
    `${INTERNAL_ONLY_MARKER}\n${body}`,
  ]) {
    assert.throws(
      () => splitBilingualNotes(invalid),
      /release notes|heading|separator|own line|categories|tag body/,
      invalid,
    );
  }
});

test('read annotated stable and beta tags and reject missing, lightweight or malformed tags', async () => {
  const root = await mkdtemp(join(tmpdir(), 'ossia-tag-notes-'));
  const git = (...args) => runGit(args, root);
  try {
    await git('init', '--quiet');
    await git('config', 'user.name', 'Release Test');
    await git('config', 'user.email', 'test@example.com');
    await git('config', 'tag.gpgSign', 'false');
    await git('commit', '--allow-empty', '--no-gpg-sign', '-m', `Ossia v1.0.0\n\n${body}`);
    await assert.rejects(releaseNotes('v1.0.0', root), /annotated tag/);
    await git('tag', 'v1.0.0');
    await assert.rejects(releaseNotes('v1.0.0', root), /annotated tag/);

    const annotate = (tag, message) => git('tag', '-a', tag, '--cleanup=whitespace', '-m', message);
    await annotate('v1.0.1', 'Ossia v1.0.1');
    await assert.rejects(releaseNotes('v1.0.1', root), /must include release notes/);
    await annotate('v1.0.2', `Ossia v1.0.3\n\n${body}`);
    await assert.rejects(releaseNotes('v1.0.2', root), /Ossia v1.0.2/);
    const cli = fileURLToPath(new URL('../../../scripts/release/notes.mjs', import.meta.url));
    const preview = (tag) =>
      execFileSync(process.execPath, [cli, tag, '--message-file', 'message.md'], {
        cwd: root,
        encoding: 'utf8',
        stdio: 'pipe',
      });
    await writeFile(join(root, 'message.md'), 'Ossia v1.1.0-beta.1\n' + body);
    assert.throws(() => preview('v1.1.0-beta.1'), /blank line/);
    await writeFile(
      join(root, 'message.md'),
      ('Ossia v1.1.0-beta.1  \n\n\n' + body).replaceAll('\n', '\r\n'),
    );
    const approved = preview('v1.1.0-beta.1');
    assert.equal(await git('tag', '--list', 'v1.1.0-beta.1'), '');
    await git('tag', '-a', 'v1.1.0-beta.1', '--cleanup=whitespace', '-F', 'message.md');
    assert.equal(await releaseNotes('v1.1.0-beta.1', root), approved);
    assert.equal(
      await releaseNotes('v1.1.0-beta.1', root),
      [english, installationNotes('en'), CHINESE_MARKER, chinese, installationNotes('zh')].join(
        '\n\n',
      ) + '\n',
    );
    await writeFile(join(root, 'message.md'), `Ossia v1.1.0\n\n${INTERNAL_ONLY_MARKER}`);
    const maintenancePreview = preview('v1.1.0');
    await annotate('v1.1.0', `Ossia v1.1.0\n\n${INTERNAL_ONLY_MARKER}`);
    const maintenance = await releaseNotes('v1.1.0', root);
    assert.equal(maintenance, maintenancePreview);
    assert.ok(maintenance.startsWith(INTERNAL_ONLY_MARKER));
    assert.match(maintenance, /internal maintenance only/);
    assert.ok(
      maintenance.includes(`${installationNotes('en')}\n\n${CHINESE_MARKER}\n\n本次更新仅内部维护`),
    );
    assert.ok(maintenance.endsWith(installationNotes('zh') + '\n'));
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
