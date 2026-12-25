import { createContext, useContext, useMemo } from 'react';
import type { ReactNode } from 'react';

import type { UiLanguage } from './generated/protocol.ts';
import { messages } from './i18n/messages.ts';
import type { MessageKey } from './i18n/messages.ts';

export { messages };
export type { MessageKey } from './i18n/messages.ts';

type Variables = Record<string, string | number>;

const Language = createContext<UiLanguage>('en-US');

/** Use the same locale for the viewer and controls provided by the host application. */
export function I18nProvider({
  language,
  children,
}: {
  language: UiLanguage;
  children: ReactNode;
}) {
  return <Language.Provider value={language}>{children}</Language.Provider>;
}

/** Bind a typed message catalog to the locale of the closest viewer or host. */
export function createI18n<Key extends string>(catalog: Record<UiLanguage, Record<Key, string>>) {
  function translate(language: UiLanguage, key: Key, values: Variables = {}) {
    return Object.entries(values).reduce<string>(
      (text, [name, value]) => text.replaceAll(`{${name}}`, String(value)),
      catalog[language][key],
    );
  }

  function useI18n() {
    const language = useContext(Language);
    return useMemo(
      () => ({
        language,
        t: (key: Key, values?: Variables) => translate(language, key, values),
      }),
      [language],
    );
  }

  return { translate, useI18n };
}

export const { translate, useI18n } = createI18n<MessageKey>(messages);
