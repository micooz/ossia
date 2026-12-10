import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState, type Dispatch, type SetStateAction } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { Input } from '../../components/ui/input.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type {
  AudiverisInstallStatus,
  AudiverisLanguageStatus,
  CopisteriaStatus,
  HomrStatus,
  ManagementPreferences,
  OssiaOmrProvider,
  OssiaOmrSettingsChange,
  RealEsrganInstallStatus,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { AudiverisLanguages } from './AudiverisLanguages.tsx';
import { CopisteriaSettings } from './CopisteriaSettings.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';
import { HomrSettings } from './HomrSettings.tsx';
import { RealEsrganSettings } from './RealEsrganSettings.tsx';
import { Segmented } from './ui.tsx';

export function OmrSettingsPage({
  native,
  preferences,
  busy,
  installStatus,
  setInstallStatus,
  languages,
  setLanguages,
  copisteriaStatus,
  setCopisteriaStatus,
  homrStatus,
  setHomrStatus,
  realEsrganStatus,
  setRealEsrganStatus,
  onOssiaOmrSave,
  onOssiaOmrClearToken,
  onAudiverisChanged,
  notify,
}: {
  native: boolean;
  preferences: ManagementPreferences | null;
  busy: boolean;
  installStatus: AudiverisInstallStatus | null;
  setInstallStatus: Dispatch<SetStateAction<AudiverisInstallStatus | null>>;
  languages: AudiverisLanguageStatus[];
  setLanguages: Dispatch<SetStateAction<AudiverisLanguageStatus[]>>;
  copisteriaStatus: CopisteriaStatus | null;
  setCopisteriaStatus: (status: CopisteriaStatus) => void;
  homrStatus: HomrStatus | null;
  setHomrStatus: (status: HomrStatus) => void;
  realEsrganStatus: RealEsrganInstallStatus | null;
  setRealEsrganStatus: (status: RealEsrganInstallStatus) => void;
  onOssiaOmrSave: (change: OssiaOmrSettingsChange) => Promise<boolean>;
  onOssiaOmrClearToken: (service: OssiaOmrProvider) => Promise<boolean>;
  onAudiverisChanged: (enabled: boolean) => void;
  notify: (message: string, kind?: ToastKind) => void;
}) {
  const { t } = useI18n();
  const disabled = !native || !preferences || busy;
  const [ossiaOmrProvider, setOssiaOmrProvider] = useState<OssiaOmrProvider>(
    preferences?.ossiaOmrProvider ?? 'custom',
  );
  const [ossiaOmrUrl, setOssiaOmrUrl] = useState(preferences?.ossiaOmrUrl ?? '');
  const [ossiaOmrToken, setOssiaOmrToken] = useState('');
  const [ossiaOmrBusy, setOssiaOmrBusy] = useState(false);
  const [audiverisDeleting, setAudiverisDeleting] = useState(false);
  const lastInstallError = useRef<string | null>(null);
  const lastCleanupError = useRef<string | null>(null);
  const lastStatusError = useRef<string | null>(null);
  const audiverisChange = useRef(0);
  const mounted = useRef(false);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!native) return;
    let active = true;
    const refresh = () =>
      void invoke<AudiverisInstallStatus>('management_audiveris_install_status')
        .then((value) => {
          if (active) {
            setInstallStatus(value);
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
  }, [native, notify, setInstallStatus]);

  useEffect(() => {
    const error = installStatus?.error ?? null;
    if (error && error !== lastInstallError.current) {
      notify(`${t('omrLocalInstall')}：${error} ${t('downloadSourceRetry')}`, 'error');
      const change = audiverisChange.current;
      void invoke<ManagementPreferences>('management_preferences')
        .then((value) => {
          if (change === audiverisChange.current) onAudiverisChanged(value.audiverisEnabled);
        })
        .catch((reason) => notify(describe(reason), 'error'));
    }
    lastInstallError.current = error;
    const cleanupError = installStatus?.cleanupError ?? null;
    if (cleanupError && cleanupError !== lastCleanupError.current) {
      notify(t('modelCleanupFailed', { model: 'Audiveris', error: cleanupError }), 'error');
    }
    lastCleanupError.current = cleanupError;
  }, [installStatus, notify, onAudiverisChanged, t]);

  async function toggleAudiveris() {
    audiverisChange.current += 1;
    const enabled = !preferences?.audiverisEnabled;
    try {
      await invoke('management_audiveris_set_enabled', { enabled });
      onAudiverisChanged(enabled);
      const value = await invoke<AudiverisInstallStatus>('management_audiveris_install_status');
      if (mounted.current) setInstallStatus(value);
    } catch (error) {
      notify(describe(error), 'error');
    }
  }

  async function updateAudiveris() {
    try {
      await invoke('management_audiveris_update');
      const value = await invoke<AudiverisInstallStatus>('management_audiveris_install_status');
      if (mounted.current) setInstallStatus(value);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    }
  }

  async function cancelAudiveris() {
    try {
      await invoke('management_audiveris_cancel');
      const value = await invoke<AudiverisInstallStatus>('management_audiveris_install_status');
      if (mounted.current) setInstallStatus(value);
    } catch (error) {
      notify(describe(error), 'error');
    }
  }

  async function deleteAudiveris() {
    audiverisChange.current += 1;
    setAudiverisDeleting(true);
    try {
      await invoke('management_audiveris_delete');
      onAudiverisChanged(false);
      const value = await invoke<AudiverisInstallStatus>('management_audiveris_install_status');
      if (mounted.current) setInstallStatus(value);
    } catch (error) {
      notify(describe(error), 'error');
      void invoke<ManagementPreferences>('management_preferences')
        .then((value) => onAudiverisChanged(value.audiverisEnabled))
        .catch((reason) => notify(describe(reason), 'error'));
    } finally {
      setAudiverisDeleting(false);
    }
  }

  const keyConfigured =
    ossiaOmrProvider === 'ossia'
      ? Boolean(preferences?.ossiaOmrTokenMasked)
      : Boolean(preferences?.ossiaOmrCustomTokenMasked);
  const maskedKey =
    ossiaOmrProvider === 'ossia'
      ? preferences?.ossiaOmrTokenMasked
      : preferences?.ossiaOmrCustomTokenMasked;
  const serviceDirty = ossiaOmrProvider !== (preferences?.ossiaOmrProvider ?? 'custom');
  const saveVisible = serviceDirty || !keyConfigured;

  useEffect(() => {
    setOssiaOmrProvider(preferences?.ossiaOmrProvider ?? 'custom');
    setOssiaOmrUrl(preferences?.ossiaOmrUrl ?? '');
    setOssiaOmrToken('');
  }, [preferences?.ossiaOmrProvider, preferences?.ossiaOmrUrl]);

  async function saveOssiaOmr(event: React.FormEvent) {
    event.preventDefault();
    setOssiaOmrBusy(true);
    try {
      if (
        await onOssiaOmrSave({
          provider: ossiaOmrProvider,
          url: ossiaOmrProvider === 'custom' ? ossiaOmrUrl.trim() || null : null,
          token: ossiaOmrToken.trim() || null,
          clearUrl: ossiaOmrProvider === 'custom' && !ossiaOmrUrl.trim(),
          clearToken: false,
        })
      ) {
        setOssiaOmrToken('');
      }
    } finally {
      setOssiaOmrBusy(false);
    }
  }

  async function clearOssiaOmrToken() {
    setOssiaOmrBusy(true);
    try {
      if (await onOssiaOmrClearToken(ossiaOmrProvider)) setOssiaOmrToken('');
    } finally {
      setOssiaOmrBusy(false);
    }
  }

  async function saveOssiaOmrProvider(service: OssiaOmrProvider) {
    setOssiaOmrProvider(service);
    setOssiaOmrToken('');
    setOssiaOmrBusy(true);
    try {
      const saved = await onOssiaOmrSave({
        provider: service,
        url: service === 'custom' ? (preferences?.ossiaOmrUrl ?? null) : null,
        token: null,
        clearUrl: false,
        clearToken: false,
      });
      if (!saved) setOssiaOmrProvider(preferences?.ossiaOmrProvider ?? 'custom');
    } finally {
      setOssiaOmrBusy(false);
    }
  }

  async function saveOssiaOmrUrl() {
    if (ossiaOmrProvider !== 'custom' || !native || !preferences || busy || ossiaOmrBusy) return;
    const url = ossiaOmrUrl.trim();
    if (url === (preferences.ossiaOmrUrl ?? '')) return;
    setOssiaOmrBusy(true);
    try {
      await onOssiaOmrSave({
        provider: 'custom',
        url: url || null,
        token: null,
        clearUrl: !url,
        clearToken: false,
      });
    } finally {
      setOssiaOmrBusy(false);
    }
  }

  return (
    <section className="page-section settings-page" aria-labelledby="omr-title">
      <div className="page-intro">
        <h1 id="omr-title">{t('scoreTranscription')}</h1>
        <p>
          {t('scoreTranscriptionDescription')}
          <br />
          {t('scoreTranscriptionOptional')}
        </p>
      </div>
      <div className="settings-groups">
        <h2 className="settings-divider">{t('scoreTranscriptionModels')}</h2>
        <CopisteriaSettings
          native={native}
          notify={notify}
          status={copisteriaStatus}
          setStatus={setCopisteriaStatus}
        />
        <HomrSettings
          native={native}
          notify={notify}
          status={homrStatus}
          setStatus={setHomrStatus}
        />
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
                    disabled={disabled}
                    onClick={() => void cancelAudiveris()}
                  >
                    {t('cancel')}
                  </button>
                )}
                {installStatus?.updateAvailable && !installStatus.downloading && (
                  <button
                    className="secondary-button"
                    type="button"
                    disabled={disabled}
                    onClick={() => void updateAudiveris()}
                  >
                    {t('omrLocalUpdate')}
                  </button>
                )}
                {installStatus?.installed && (
                  <DeleteDownloadButton
                    label="Audiveris"
                    disabled={disabled || audiverisDeleting || installStatus.downloading}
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
                    disabled={disabled || audiverisDeleting || !installStatus?.supported}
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
                languages={languages}
                setLanguages={setLanguages}
                notify={notify}
              />
            )}
          </div>
        </section>
        <section className="settings-group" aria-labelledby="ossia-omr-title">
          <h3 className="settings-group-title" id="ossia-omr-title">
            Ossia OMR
          </h3>
          <form className="settings-list" onSubmit={(event) => void saveOssiaOmr(event)}>
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label" id="omr-enabled-label">
                  {t('ossiaOmrEnabled')}
                </span>
                <span className="setting-note" id="omr-enabled-description">
                  {t('omrEnabledDescription')}
                </span>
              </div>
              {native && !preferences ? (
                <span className="setting-note" role="status">
                  {t('loading')}
                </span>
              ) : (
                <button
                  className="switch"
                  type="button"
                  role="switch"
                  aria-labelledby="omr-enabled-label"
                  aria-describedby="omr-enabled-description"
                  aria-checked={preferences?.ossiaOmrEnabled ?? false}
                  disabled={disabled || ossiaOmrBusy}
                  onClick={() =>
                    void onOssiaOmrSave({
                      provider: ossiaOmrProvider,
                      enabled: !preferences?.ossiaOmrEnabled,
                      url: null,
                      token: null,
                      clearUrl: false,
                      clearToken: false,
                    })
                  }
                >
                  <span />
                </button>
              )}
            </div>
            {preferences?.ossiaOmrEnabled && (
              <>
                <div className="settings-row">
                  <div className="setting-copy">
                    <span className="setting-label">{t('ossiaOmrProvider')}</span>
                    <span className="setting-note">
                      {t('omrServiceDescription')}{' '}
                      <a
                        className="omr-docs-link"
                        href="https://github.com/micooz/ossia/blob/main/packages/ossia-api/deploy/README.md"
                        target="_blank"
                        rel="noreferrer"
                        aria-label={t('omrSelfHostedDocs')}
                        title={t('omrSelfHostedDocs')}
                        onClick={(event) => {
                          if (native) {
                            event.preventDefault();
                            void invoke('open_external_url', {
                              url: 'https://github.com/micooz/ossia/blob/main/packages/ossia-api/deploy/README.md',
                            }).catch((error) => notify(describe(error), 'error'));
                          }
                        }}
                      >
                        <ExternalLink aria-hidden="true" />
                      </a>
                      {t('omrDocsPunctuation')}
                    </span>
                  </div>
                  <Segmented
                    ariaLabel={t('ossiaOmrProvider')}
                    value={ossiaOmrProvider}
                    disabled={!native || !preferences || busy || ossiaOmrBusy}
                    options={[
                      { value: 'ossia', label: t('omrServiceOssia') },
                      { value: 'custom', label: t('omrServiceCustom') },
                    ]}
                    onChange={(value) => void saveOssiaOmrProvider(value as OssiaOmrProvider)}
                  />
                </div>
                {ossiaOmrProvider === 'custom' && (
                  <div className="settings-row github-token-row">
                    <div className="setting-copy">
                      <span className="setting-label">{t('ossiaOmrUrl')}</span>
                      <span className="setting-note">{t('omrUrlDescription')}</span>
                    </div>
                    <div className="github-token-control">
                      <Input
                        className="github-token-input omr-settings-input"
                        type="text"
                        inputMode="url"
                        autoComplete="off"
                        spellCheck={false}
                        aria-label={t('ossiaOmrUrl')}
                        placeholder="https://omr.example.com"
                        value={ossiaOmrUrl}
                        disabled={!native || !preferences || busy || ossiaOmrBusy}
                        onChange={(event) => {
                          setOssiaOmrUrl(event.target.value);
                        }}
                        onBlur={() => void saveOssiaOmrUrl()}
                      />
                    </div>
                  </div>
                )}
                <div className="settings-row github-token-row">
                  <div className="setting-copy">
                    <span className="setting-label">{t('ossiaOmrToken')}</span>
                    <span className="setting-note">{t('omrTokenDescription')}</span>
                  </div>
                  <div className="github-token-control">
                    {keyConfigured ? (
                      <div className="github-token-configured">
                        <code className="github-token-masked">{maskedKey}</code>
                        {serviceDirty && (
                          <button
                            className="secondary-button"
                            type="submit"
                            disabled={!native || !preferences || busy || ossiaOmrBusy}
                          >
                            {ossiaOmrBusy ? t('working') : t('save')}
                          </button>
                        )}
                        <button
                          className="secondary-button"
                          type="button"
                          disabled={!native || !preferences || busy || ossiaOmrBusy}
                          onClick={() => void clearOssiaOmrToken()}
                        >
                          {t('remove')}
                        </button>
                      </div>
                    ) : (
                      <div className="omr-settings-inline">
                        <Input
                          className="github-token-input omr-settings-input"
                          type="password"
                          autoComplete="off"
                          autoCapitalize="off"
                          spellCheck={false}
                          aria-label={t('ossiaOmrToken')}
                          placeholder={t('ossiaOmrToken')}
                          value={ossiaOmrToken}
                          disabled={!native || !preferences || busy || ossiaOmrBusy}
                          onChange={(event) => {
                            setOssiaOmrToken(event.target.value);
                          }}
                        />
                        <div className="omr-settings-actions">
                          <button
                            className="secondary-button"
                            type="submit"
                            disabled={
                              !native || !preferences || busy || ossiaOmrBusy || !saveVisible
                            }
                          >
                            {ossiaOmrBusy ? t('working') : t('save')}
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                </div>
              </>
            )}
          </form>
        </section>
        <h2 className="settings-divider">{t('audioAuxiliaryModels')}</h2>
        <RealEsrganSettings
          native={native}
          notify={notify}
          status={realEsrganStatus}
          setStatus={setRealEsrganStatus}
        />
      </div>
    </section>
  );
}
