import { messages as viewerMessages, useI18n as useViewerI18n } from '@ossia/viewer/i18n.tsx';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test } from 'vite-plus/test';

import { I18nProvider, useI18n } from '../src/i18n.tsx';
import { messages } from '../src/i18n/messages.ts';

function Labels() {
  const ui = useI18n();
  const viewer = useViewerI18n();
  return [ui.t('jobKindImport'), viewer.t('loopMeasures', { start: 2, end: 3 })].join(' · ');
}

test('the host locale applies to both editor controls and viewer labels', () => {
  expect(renderToStaticMarkup(createElement(Labels))).toBe('Import · Measures 2–3');
  expect(
    renderToStaticMarkup(
      createElement(I18nProvider, { language: 'zh-CN', children: createElement(Labels) }),
    ),
  ).toBe('导入 · 第 2–3 小节');
});

test('each editor catalog includes the corresponding viewer messages', () => {
  for (const language of ['en-US', 'zh-CN'] as const) {
    expect(messages[language]).toMatchObject(viewerMessages[language]);
    expect(viewerMessages[language]).not.toHaveProperty('jobKindImport');
  }
});
