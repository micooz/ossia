import { describe } from '@ossia/viewer/errors.ts';
import { invoke } from '@tauri-apps/api/core';
import { Box, ExternalLink, Puzzle } from 'lucide-react';
import { useEffect, useRef } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import type {
  AudiverisInstallStatus,
  AudiverisLanguageStatus,
  CopisteriaStatus,
  HomrStatus,
  ManagementPreferences,
  RealEsrganInstallStatus,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ModelControl } from '../hooks/useModelStatus.ts';
import { AudiverisLanguages } from './AudiverisLanguages.tsx';
import { CopisteriaSettings } from './CopisteriaSettings.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';
import { HomrSettings } from './HomrSettings.tsx';
import { RealEsrganSettings } from './RealEsrganSettings.tsx';

export function OmrSettingsPage({
  native,
  preferences,
  busy,
  copisteria,
  homr,
  audiveris,
  languages,
  realEsrgan,
  onAudiverisChanged,
  notify,
}: {
  native: boolean;
  preferences: ManagementPreferences | null;
  busy: boolean;
  copisteria: ModelControl<CopisteriaStatus>;
  homr: ModelControl<HomrStatus>;
  audiveris: ModelControl<AudiverisInstallStatus>;
  languages: ModelControl<AudiverisLanguageStatus[]>;
  realEsrgan: ModelControl<RealEsrganInstallStatus>;
  onAudiverisChanged: (enabled?: boolean) => void;
  notify: (message: string, kind?: ToastKind) => void;
}) {
  const { t } = useI18n();
  const disabled = !native || !preferences || busy;
  const { status: installStatus } = audiveris;
  const lastInstallError = useRef<string | null>(null);
  const lastCleanupError = useRef<string | null>(null);
  useEffect(() => {
    const error = installStatus?.error ?? null;
    if (error && error !== lastInstallError.current) {
      notify(`${t('omrLocalInstall')}：${error} ${t('downloadSourceRetry')}`, 'error');
      onAudiverisChanged();
    }
    lastInstallError.current = error;
    const cleanupError = installStatus?.cleanupError ?? null;
    if (cleanupError && cleanupError !== lastCleanupError.current) {
      notify(t('modelCleanupFailed', { model: 'Audiveris', error: cleanupError }), 'error');
    }
    lastCleanupError.current = cleanupError;
  }, [installStatus, notify, onAudiverisChanged, t]);

  function toggleAudiveris() {
    const enabled = !preferences?.audiverisEnabled;
    return audiveris.action('management_audiveris_set_enabled', { enabled }, () =>
      onAudiverisChanged(enabled),
    );
  }

  async function deleteAudiveris() {
    const deleted = await audiveris.action('management_audiveris_delete', undefined, () =>
      onAudiverisChanged(false),
    );
    if (!deleted) onAudiverisChanged();
  }

  return (
    <section className="page-section settings-page" aria-labelledby="omr-title">
      <div className="page-intro">
        <h1 id="omr-title">{t('scoreTranscription')}</h1>
        <p>{t('scoreTranscriptionDescription')}</p>
      </div>
      <div className="settings-groups">
        <h2 className="settings-divider">
          <Box aria-hidden="true" />
          {t('scoreTranscriptionModels')}
        </h2>
        <HomrSettings native={native} notify={notify} control={homr} />
        <CopisteriaSettings native={native} notify={notify} control={copisteria} />
        <section className="settings-group" aria-labelledby="audiveris-title">
          <h3 className="settings-group-title" id="audiveris-title">
            Audiveris
            <a
              className="omr-docs-link audiveris-link"
              href="https://github.com/Audiveris/audiveris"
              target="_blank"
              rel="noreferrer"
              aria-label={t('omrAudiverisWebsite')}
              title={t('omrAudiverisWebsite')}
              onClick={(event) => {
                if (native) {
                  event.preventDefault();
                  void invoke('open_external_url', {
                    url: 'https://github.com/Audiveris/audiveris',
                  }).catch((error) => notify(describe(error), 'error'));
                }
              }}
            >
              <ExternalLink aria-hidden="true" />
            </a>
          </h3>
          <div className="settings-list">
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label" id="audiveris-enabled-label">
                  {t('omrLocalInstall')}
                </span>
                <span className="setting-note" id="audiveris-enabled-description">
                  {t(installStatus?.descriptionKey ?? 'omrLocalLicense')}
                  <br />
                  {t(
                    installStatus?.installed
                      ? 'omrLocalInstalledDescription'
                      : 'omrLocalDownloadDescription',
                    {
                      version: installStatus?.installedVersion
                        ? ` ${installStatus.installedVersion}`
                        : installStatus?.targetVersion && !installStatus.installed
                          ? ` ${installStatus.targetVersion}`
                          : '',
                    },
                  )}
                  {installStatus?.updateAvailable &&
                    installStatus.targetVersion &&
                    t('omrLocalAvailableVersion', { version: installStatus.targetVersion })}
                </span>
                {installStatus && !installStatus.supported && (
                  <span className="setting-note">{t('omrLocalUnsupported')}</span>
                )}
              </div>
              <div className="omr-install-control">
                {installStatus?.downloading && (
                  <span className="setting-note" role="status">
                    {t('omrLocalDownloading', { percent: installStatus.progress })}
                  </span>
                )}
                {installStatus?.downloading && installStatus.installed && (
                  <button
                    className="secondary-button"
                    type="button"
                    aria-label={t('modelCancelUpdateAction', { model: 'Audiveris' })}
                    disabled={disabled || audiveris.busy}
                    onClick={() => void audiveris.action('management_audiveris_cancel')}
                  >
                    {t('cancel')}
                  </button>
                )}
                {installStatus?.updateAvailable && !installStatus.downloading && (
                  <button
                    className="secondary-button"
                    type="button"
                    disabled={disabled || audiveris.busy}
                    onClick={() => void audiveris.action('management_audiveris_update')}
                  >
                    {t('omrLocalUpdate')}
                  </button>
                )}
                {installStatus?.installed && (
                  <DeleteDownloadButton
                    label="Audiveris"
                    disabled={disabled || audiveris.busy || installStatus.downloading}
                    onDelete={() => void deleteAudiveris()}
                  />
                )}
                {native && !preferences ? (
                  <span className="setting-note" role="status">
                    {t('loading')}
                  </span>
                ) : (
                  <button
                    className="switch"
                    type="button"
                    role="switch"
                    aria-labelledby="audiveris-enabled-label"
                    aria-describedby="audiveris-enabled-description"
                    aria-checked={preferences?.audiverisEnabled ?? false}
                    disabled={disabled || audiveris.busy || !installStatus?.supported}
                    data-unavailable={!installStatus?.supported || undefined}
                    onClick={() => void toggleAudiveris()}
                  >
                    <span />
                  </button>
                )}
              </div>
            </div>
            {native && (
              <AudiverisLanguages
                disabled={disabled || !installStatus?.supported}
                serviceEnabled={preferences?.audiverisEnabled ?? false}
                control={languages}
                notify={notify}
              />
            )}
          </div>
        </section>
        <h2 className="settings-divider">
          <Puzzle aria-hidden="true" />
          {t('audioAuxiliaryModels')}
        </h2>
        <RealEsrganSettings native={native} notify={notify} control={realEsrgan} />
      </div>
    </section>
  );
}
