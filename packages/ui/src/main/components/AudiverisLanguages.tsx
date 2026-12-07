import { invoke } from '@tauri-apps/api/core';
import { useEffect, useRef, useState, type Dispatch, type SetStateAction } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type { AudiverisLanguage, AudiverisLanguageStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

export function AudiverisLanguages({
  disabled,
  serviceEnabled,
  languages,
  setLanguages,
  notify,
}: {
  disabled: boolean;
  serviceEnabled: boolean;
  languages: AudiverisLanguageStatus[];
  setLanguages: Dispatch<SetStateAction<AudiverisLanguageStatus[]>>;
  notify: (message: string, kind?: ToastKind) => void;
}) {
  const { t } = useI18n();
  const [pending, setPending] = useState<AudiverisLanguage | null>(null);
  const mounted = useRef(false);
  const lastErrors = useRef<Partial<Record<AudiverisLanguage, string | null>>>({});
  const lastStatusError = useRef<string | null>(null);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    const refresh = () =>
      void invoke<AudiverisLanguageStatus[]>('management_audiveris_languages_status')
        .then((value) => {
          if (active) {
            setLanguages(value);
            lastStatusError.current = null;
          }
        })
        .catch((error) => {
          if (active) {
            const message = describe(error);
            if (message !== lastStatusError.current) notify(message, 'error');
            lastStatusError.current = message;
          }
        });
    refresh();
    const timer = window.setInterval(refresh, 500);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [notify, setLanguages]);

  useEffect(() => {
    const errors: string[] = [];
    for (const language of languages) {
      if (language.error && language.error !== lastErrors.current[language.language]) {
        const label =
          language.language === 'eng' ? t('omrLanguageEnglish') : t('omrLanguageChinese');
        errors.push(`${label}：${language.error}`);
      }
      lastErrors.current[language.language] = language.error;
    }
    if (errors.length) notify(`${errors.join('；')} ${t('downloadSourceRetry')}`, 'error');
  }, [languages, notify, t]);

  async function toggle(language: AudiverisLanguageStatus) {
    setPending(language.language);
    try {
      await invoke('management_audiveris_language_set_enabled', {
        language: language.language,
        enabled: !language.enabled,
      });
      const value = await invoke<AudiverisLanguageStatus[]>(
        'management_audiveris_languages_status',
      );
      if (mounted.current) setLanguages(value);
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      setPending(null);
    }
  }

  async function update(language: AudiverisLanguageStatus) {
    setPending(language.language);
    try {
      await invoke('management_audiveris_language_update', { language: language.language });
      const value = await invoke<AudiverisLanguageStatus[]>(
        'management_audiveris_languages_status',
      );
      if (mounted.current) setLanguages(value);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    } finally {
      setPending(null);
    }
  }

  async function cancel(language: AudiverisLanguageStatus) {
    setPending(language.language);
    try {
      await invoke('management_audiveris_language_cancel', { language: language.language });
      const value = await invoke<AudiverisLanguageStatus[]>(
        'management_audiveris_languages_status',
      );
      if (mounted.current) setLanguages(value);
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      setPending(null);
    }
  }

  async function remove(language: AudiverisLanguageStatus) {
    setPending(language.language);
    try {
      await invoke('management_audiveris_language_delete', { language: language.language });
      const value = await invoke<AudiverisLanguageStatus[]>(
        'management_audiveris_languages_status',
      );
      if (mounted.current) setLanguages(value);
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      setPending(null);
    }
  }

  return (
    <>
      {languages.map((language) => {
        if (!serviceEnabled) return null;
        const label =
          language.language === 'eng' ? t('omrLanguageEnglish') : t('omrLanguageChinese');
        const note =
          language.language === 'eng'
            ? t(
                language.installed
                  ? 'omrLanguageEnglishInstalledDescription'
                  : 'omrLanguageEnglishDescription',
              )
            : t(
                language.installed
                  ? 'omrLanguageChineseInstalledDescription'
                  : 'omrLanguageChineseDescription',
              );
        const id = `audiveris-language-${language.language}`;
        return (
          <div className="settings-row" key={language.language}>
            <div className="setting-copy">
              <span className="setting-label" id={id}>
                {label}
              </span>
              <span className="setting-note" id={`${id}-description`}>
                {note}
                {language.installed && t('omrLanguageDownloadedUnknown')}
                {language.updateAvailable && t('omrLanguageUpdateAvailable')}
                {language.installed && t('omrLanguageEnd')}
              </span>
            </div>
            <div className="omr-install-control">
              {language.downloading && (
                <span className="setting-note" role="status">
                  {t('omrLocalDownloading', { percent: language.progress })}
                </span>
              )}
              {language.downloading && language.installed && (
                <button
                  className="secondary-button"
                  type="button"
                  aria-label={t('modelCancelUpdateAction', { model: label })}
                  disabled={disabled || pending !== null}
                  onClick={() => void cancel(language)}
                >
                  {t('cancel')}
                </button>
              )}
              {language.updateAvailable && !language.downloading && (
                <button
                  className="secondary-button"
                  type="button"
                  disabled={disabled || !serviceEnabled || pending !== null}
                  aria-label={t('omrLanguageUpdate', { language: label })}
                  onClick={() => void update(language)}
                >
                  {t('omrLocalUpdate')}
                </button>
              )}
              {language.installed && (
                <DeleteDownloadButton
                  label={label}
                  disabled={disabled || pending !== null || language.downloading}
                  onDelete={() => void remove(language)}
                />
              )}
              <button
                className="switch"
                type="button"
                role="switch"
                aria-labelledby={id}
                aria-describedby={`${id}-description`}
                aria-checked={language.enabled}
                disabled={disabled || !serviceEnabled || pending !== null}
                onClick={() => void toggle(language)}
              >
                <span />
              </button>
            </div>
          </div>
        );
      })}
    </>
  );
}
