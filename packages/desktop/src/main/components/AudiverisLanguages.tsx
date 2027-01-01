import { useEffect, useRef } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import type { AudiverisLanguage, AudiverisLanguageStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ModelControl } from '../hooks/useModelStatus.ts';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

export function AudiverisLanguages({
  disabled,
  serviceEnabled,
  control,
  notify,
}: {
  disabled: boolean;
  serviceEnabled: boolean;
  control: ModelControl<AudiverisLanguageStatus[]>;
  notify: (message: string, kind?: ToastKind) => void;
}) {
  const { t } = useI18n();
  const { status: languages, busy, action } = control;
  const lastErrors = useRef<Partial<Record<AudiverisLanguage, string | null>>>({});

  useEffect(() => {
    if (!languages) return;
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

  return (
    <>
      {languages?.map((language) => {
        if (!serviceEnabled) return null;
        const label =
          language.language === 'eng' ? t('omrLanguageEnglish') : t('omrLanguageChinese');
        const note =
          language.language === 'eng'
            ? t(language.installed ? language.descriptionKey : 'omrLanguageEnglishDescription')
            : t(language.installed ? language.descriptionKey : 'omrLanguageChineseDescription');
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
                  disabled={disabled || busy}
                  onClick={() =>
                    void action('management_audiveris_language_cancel', {
                      language: language.language,
                    })
                  }
                >
                  {t('cancel')}
                </button>
              )}
              {language.updateAvailable && !language.downloading && (
                <button
                  className="secondary-button"
                  type="button"
                  disabled={disabled || !serviceEnabled || busy}
                  aria-label={t('omrLanguageUpdate', { language: label })}
                  onClick={() =>
                    void action('management_audiveris_language_update', {
                      language: language.language,
                    })
                  }
                >
                  {t('omrLocalUpdate')}
                </button>
              )}
              {language.installed && (
                <DeleteDownloadButton
                  label={label}
                  disabled={disabled || busy || language.downloading}
                  onDelete={() =>
                    void action('management_audiveris_language_delete', {
                      language: language.language,
                    })
                  }
                />
              )}
              <button
                className="switch"
                type="button"
                role="switch"
                aria-labelledby={id}
                aria-describedby={`${id}-description`}
                aria-checked={language.enabled}
                disabled={disabled || !serviceEnabled || busy}
                onClick={() =>
                  void action('management_audiveris_language_set_enabled', {
                    language: language.language,
                    enabled: !language.enabled,
                  })
                }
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
