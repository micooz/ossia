import { createI18n } from '@ossia/viewer/i18n.tsx';

import type { UiLanguage } from './generated/protocol.ts';
import { messages } from './i18n/messages.ts';
import type { MessageKey } from './i18n/messages.ts';

export type { MessageKey } from './i18n/messages.ts';

export { I18nProvider } from '@ossia/viewer/i18n.tsx';

export const { translate, useI18n } = createI18n<MessageKey>(messages);

export function matchSystemLanguage(languages: readonly string[]): UiLanguage {
  for (const language of languages) {
    const primary = /^([a-z]{2,8})(?:[-_][a-z0-9]{1,8})*$/i.exec(language)?.[1]?.toLowerCase();
    if (primary === 'zh') return 'zh-CN';
    if (primary === 'en') return 'en-US';
  }
  return 'en-US';
}

export function formatDate(language: UiLanguage, value: string) {
  return new Date(value).toLocaleString(language);
}

export function jobKindKey(kind: string): MessageKey {
  if (kind === 'import') return 'jobKindImport';
  if (kind === 'check') return 'jobKindCheck';
  if (kind === 'render') return 'jobKindRender';
  if (kind === 'export') return 'jobKindExport';
  if (kind === 'restore') return 'jobKindRestore';
  return 'jobKindPreview';
}

export function jobStateKey(state: string): MessageKey {
  if (state === 'queued') return 'jobStateQueued';
  if (state === 'running') return 'jobStateRunning';
  if (state === 'done') return 'jobStateDone';
  if (state === 'cancelled') return 'jobStateCancelled';
  return 'jobStateError';
}

export function phaseKey(phase: string): MessageKey {
  if (phase === 'queued') return 'phaseQueued';
  if (phase === 'converting') return 'phaseConverting';
  if (phase === 'finished') return 'phaseFinished';
  if (phase === 'failed') return 'phaseFailed';
  if (phase === 'cancelled') return 'phaseCancelled';
  return 'phaseCompiling';
}
