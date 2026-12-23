import { pathToFileURL } from 'node:url';

import { runGit } from './git.mjs';
import { installationNotes } from './install-notes.mjs';
import { parseTag } from './version.mjs';

export const CHINESE_MARKER = '<!-- lang:zh -->';
export const INTERNAL_ONLY_MARKER = '<!-- ossia:internal-only -->';
const CATEGORY_PAIRS = [
  ['New features', '新功能'],
  ['Improvements', '改进'],
  ['Bug fixes', '错误修复'],
];

function categories(markdown, language) {
  const labels = CATEGORY_PAIRS.map((pair) => pair[language]);
  const result = [];
  let hasEntry = false;
  for (const line of markdown.split('\n')) {
    if (!line.trim()) continue;
    if (line.trimStart().startsWith('#')) {
      if (result.length && !hasEntry) throw new Error('empty release notes category');
      const index = labels.findIndex((label) => line.trimEnd() === `## ${label}`);
      if (index <= (result.at(-1) ?? -1)) {
        throw new Error(`use only these level-2 headings in order: ${labels.join(', ')}`);
      }
      result.push(index);
      hasEntry = false;
    } else if (result.length && /^-\s+\S/.test(line)) {
      hasEntry = true;
    } else if (!hasEntry || !/^  \S/.test(line)) {
      throw new Error('expected a category heading followed by Markdown bullets (- text)');
    }
  }
  if (!hasEntry) throw new Error('empty release notes section or category');
  return result;
}

/** Validate the tag body before adding the localized installation sections. */
export function splitBilingualNotes(markdown) {
  const body = markdown.replaceAll('\r\n', '\n').trim();
  if (!body) throw new Error('annotated tag must include release notes');
  if (body === INTERNAL_ONLY_MARKER) {
    return [
      `${INTERNAL_ONLY_MARKER}\n\nThis release contains internal maintenance only; app features and behavior remain unchanged.`,
      '本次更新仅内部维护，应用功能和使用方式保持不变。',
    ];
  }
  if (body.includes(INTERNAL_ONLY_MARKER)) {
    throw new Error(`${INTERNAL_ONLY_MARKER} must be the entire tag body`);
  }
  const sections = body.split(CHINESE_MARKER);
  if (sections.length !== 2 || !body.split('\n').includes(CHINESE_MARKER)) {
    throw new Error(`expected exactly one ${CHINESE_MARKER} on its own line`);
  }
  const [english, chinese] = sections.map((section) => section.trim());
  const en = categories(english, 0);
  const zh = categories(chinese, 1);
  if (en.length !== zh.length || en.some((index, i) => index !== zh[i])) {
    throw new Error('English and Chinese changelog categories must correspond');
  }
  return [english, chinese];
}

/** Read the annotation without a tag signature or the underlying commit message. */
export async function releaseNotes(tag, root = process.cwd()) {
  parseTag(tag);
  const annotation = await runGit(
    ['tag', '--list', tag, '--format=%(objecttype)%00%(contents:subject)%00%(contents:body)'],
    root,
  );
  const [type, subject, body] = annotation.split('\0');
  if (type !== 'tag') throw new Error(`expected an annotated tag for ${tag}`);
  if (subject !== `Ossia ${tag}`) {
    throw new Error(`expected "Ossia ${tag}" followed by a blank line`);
  }
  const [english, chinese] = splitBilingualNotes(body);
  return (
    [english, installationNotes('en'), CHINESE_MARKER, chinese, installationNotes('zh')].join(
      '\n\n',
    ) + '\n'
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  releaseNotes(process.argv[2]).then(
    (notes) => process.stdout.write(notes),
    (error) => {
      console.error(`release notes: ${error.message}`);
      process.exitCode = 1;
    },
  );
}
