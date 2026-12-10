import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type {
  BeatThisStatus,
  MobimmlPianoStatus,
  MuscriptorInstallStatus,
  MuscriptorVariant,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { BeatThisSettings } from './BeatThisSettings.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';
import { DuetSettings } from './DuetSettings.tsx';
import { MobimmlPianoSettings } from './MobimmlPianoSettings.tsx';

const projectUrl = 'https://github.com/muscriptor/muscriptor';
const issuesUrl = 'https://github.com/micooz/ossia/issues';
const models: { id: MuscriptorVariant; label: string; size: string; source: string }[] = [
  {
    id: 'small-fp32',
    label: 'Small FP32',
    size: '393 MiB',
    source: 'ossia-music/muscriptor-onnx',
  },
  {
    id: 'medium-fp8',
    label: 'Medium FP8',
    size: '306 MiB',
    source: 'ossia-music/muscriptor-onnx',
  },
  {
    id: 'medium-fp16',
    label: 'Medium FP16',
    size: '593 MiB',
    source: 'ossia-music/muscriptor-onnx',
  },
];

export function AudioSettingsPage({
  native,
  notify,
  status,
  setStatus,
  beatThisStatus,
  setBeatThisStatus,
  pianoStatus,
  setPianoStatus,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  status: MuscriptorInstallStatus | null;
  setStatus: (status: MuscriptorInstallStatus) => void;
  beatThisStatus: BeatThisStatus | null;
  setBeatThisStatus: (status: BeatThisStatus) => void;
  pianoStatus: MobimmlPianoStatus | null;
  setPianoStatus: (status: MobimmlPianoStatus) => void;
}) {
  const { t } = useI18n();
  const mounted = useRef(false);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const statusRequest = useRef(0);
  const lastError = useRef<string | null>(null);
  const lastModelErrors = useRef<Partial<Record<MuscriptorVariant, string | null>>>({});
  const lastCleanupErrors = useRef<Partial<Record<MuscriptorVariant, string | null>>>({});

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!native) return;
    let active = true;
    const refresh = () => {
      if (busyRef.current) return;
      const request = ++statusRequest.current;
      void invoke<MuscriptorInstallStatus>('management_muscriptor_status')
        .then((value) => {
          if (active && request === statusRequest.current && !busyRef.current) {
            setStatus(value);
            lastError.current = null;
          }
        })
        .catch((error) => {
          if (active && request === statusRequest.current && !busyRef.current) {
            const message = describe(error);
            if (message !== lastError.current) notify(message, 'error');
            lastError.current = message;
          }
        });
    };
    refresh();
    const timer = window.setInterval(refresh, 1000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [native, notify, setStatus]);

  useEffect(() => {
    if (!status) return;
    const errors: string[] = [];
    for (const model of status.models) {
      if (model.error && model.error !== lastModelErrors.current[model.model]) {
        const label = models.find((item) => item.id === model.model)?.label ?? model.model;
        errors.push(`${label}：${model.error}`);
      }
      lastModelErrors.current[model.model] = model.error;
      if (model.cleanupError && model.cleanupError !== lastCleanupErrors.current[model.model]) {
        const label = models.find((item) => item.id === model.model)?.label ?? model.model;
        notify(
          t('modelCleanupFailed', { model: `MuScriptor ${label}`, error: model.cleanupError }),
          'error',
        );
      }
      lastCleanupErrors.current[model.model] = model.cleanupError;
    }
    if (errors.length) notify(`${errors.join('；')} ${t('downloadSourceRetry')}`, 'error');
  }, [status, notify, t]);

  async function setEnabled(enabled: boolean) {
    busyRef.current = true;
    statusRequest.current++;
    setBusy(true);
    try {
      await invoke('management_muscriptor_set_enabled', { enabled });
      const value = await invoke<MuscriptorInstallStatus>('management_muscriptor_status');
      if (mounted.current) setStatus(value);
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }

  async function setModel(model: MuscriptorVariant, enabled: boolean) {
    if (enabled) lastModelErrors.current[model] = null;
    busyRef.current = true;
    statusRequest.current++;
    setBusy(true);
    try {
      await invoke('management_muscriptor_set_model', { model, enabled });
      const value = await invoke<MuscriptorInstallStatus>('management_muscriptor_status');
      if (mounted.current) setStatus(value);
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }

  async function deleteModel(model: MuscriptorVariant) {
    busyRef.current = true;
    statusRequest.current++;
    setBusy(true);
    try {
      await invoke('management_muscriptor_delete', { model });
      const value = await invoke<MuscriptorInstallStatus>('management_muscriptor_status');
      if (mounted.current) setStatus(value);
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }

  async function modelAction(command: string, model: MuscriptorVariant) {
    busyRef.current = true;
    statusRequest.current++;
    setBusy(true);
    try {
      await invoke(command, { model });
      const value = await invoke<MuscriptorInstallStatus>('management_muscriptor_status');
      if (mounted.current) setStatus(value);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }

  return (
    <section className="page-section settings-page" aria-labelledby="audio-title">
      <div className="page-intro">
        <h1 id="audio-title">{t('audioTranscription')}</h1>
        <p>{t('audioDescription')}</p>
      </div>
      <div className="audio-experimental-notice">
        {t('audioExperimentalNotice')}
        <a
          className="omr-docs-link audiveris-link"
          href={issuesUrl}
          target="_blank"
          rel="noreferrer"
          aria-label={t('audioReportIssue')}
          title={t('audioReportIssue')}
          onClick={(event) => {
            if (native) {
              event.preventDefault();
              void invoke('open_external_url', { url: issuesUrl }).catch((error) =>
                notify(describe(error), 'error'),
              );
            }
          }}
        >
          <ExternalLink aria-hidden="true" />
        </a>
      </div>
      <div className="settings-groups">
        <h2 className="settings-divider">{t('audioTranscriptionModels')}</h2>
        <section className="settings-group" aria-labelledby="muscriptor-title">
          <h3 className="settings-group-title" id="muscriptor-title">
            MuScriptor
            <a
              className="omr-docs-link audiveris-link"
              href={projectUrl}
              target="_blank"
              rel="noreferrer"
              aria-label={t('audioProjectWebsite')}
              title={t('audioProjectWebsite')}
              onClick={(event) => {
                if (native) {
                  event.preventDefault();
                  void invoke('open_external_url', { url: projectUrl }).catch((error) =>
                    notify(describe(error), 'error'),
                  );
                }
              }}
            >
              <ExternalLink aria-hidden="true" />
            </a>
          </h3>
          <div className="settings-list">
            <div className="settings-row">
              <div className="setting-copy">
                <span className="setting-label setting-label-with-badge">
                  <span id="muscriptor-label">{t('audioEnabled')}</span>
                  <span className="setting-badge" id="muscriptor-recommended">
                    {t('modelRecommended')}
                  </span>
                </span>
                <span className="setting-note" id="muscriptor-description">
                  {t(status?.descriptionKey ?? 'audioModelDescription')}
                  {status?.supported && status.enabled && (
                    <>
                      <br />
                      {t('audioCommunityDescription')}
                    </>
                  )}
                </span>
                {status && !status.supported && (
                  <span className="setting-note">{t('audioUnsupported')}</span>
                )}
              </div>
              <div className="omr-install-control">
                {native && !status ? (
                  <span className="setting-note">{t('loading')}</span>
                ) : (
                  <button
                    className="switch"
                    type="button"
                    role="switch"
                    aria-labelledby="muscriptor-label"
                    aria-describedby="muscriptor-recommended muscriptor-description"
                    aria-checked={status?.enabled ?? false}
                    disabled={!native || busy || !status?.supported}
                    onClick={() => void setEnabled(!status?.enabled)}
                  >
                    <span />
                  </button>
                )}
              </div>
            </div>
            {(status?.enabled ||
              status?.models.some(
                (entry) => entry.updateAvailable || (entry.error && entry.installedVersion),
              )) &&
              models.map((model) => {
                const state = status.models.find((entry) => entry.model === model.id);
                if (!state) return null;
                const id = `muscriptor-${model.id}`;
                const source = state.installedSource ?? state.targetSource ?? model.source;
                return (
                  <div className="settings-row" key={model.id}>
                    <div className="setting-copy">
                      <span className="setting-label setting-label-with-badge">
                        <span id={id}>{model.label}</span>
                        {state.recommended && (
                          <span className="setting-badge" id={`${id}-recommended`}>
                            {t('modelRecommended')}
                          </span>
                        )}
                      </span>
                      <span className="setting-note" id={`${id}-description`}>
                        {t('audioSource', { source })}{' '}
                        <a
                          className="omr-docs-link audiveris-link"
                          href={`https://huggingface.co/${source}`}
                          target="_blank"
                          rel="noreferrer"
                          aria-label={`${t('audioSourceWebsite')}: ${model.label}`}
                          onClick={(event) => {
                            if (native) {
                              event.preventDefault();
                              void invoke('open_external_url', {
                                url: `https://huggingface.co/${source}`,
                              }).catch((error) => notify(describe(error), 'error'));
                            }
                          }}
                        >
                          <ExternalLink aria-hidden="true" />
                        </a>
                        {' · '}
                        {t(state.installed ? 'audioModelSize' : 'audioDownloadSize', {
                          size: model.size,
                        })}
                        {state.installed && ` · ${t('audioInstalled')}`}
                        {state.updateAvailable && ` · ${t('modelUpdateAvailable')}`}
                      </span>
                      <span className="setting-note" id={`${id}-license`}>
                        {t('audioLicense', { license: 'CC BY-NC 4.0' })}
                      </span>
                    </div>
                    <div className="omr-install-control">
                      {state.updateAvailable && !state.downloading && (
                        <button
                          className="secondary-button"
                          type="button"
                          aria-label={t('modelUpdateAction', {
                            model: `MuScriptor ${model.label}`,
                          })}
                          disabled={!native || busy}
                          onClick={() => void modelAction('management_muscriptor_update', model.id)}
                        >
                          {t('omrLocalUpdate')}
                        </button>
                      )}
                      {state.waiting && (
                        <span className="setting-note" role="status">
                          {t('audioWaiting')}
                        </span>
                      )}
                      {state.downloading && !state.waiting && (
                        <span
                          className="setting-note"
                          role="progressbar"
                          aria-label={t('audioDownloading', { percent: state.progress })}
                          aria-valuemin={0}
                          aria-valuemax={100}
                          aria-valuenow={state.progress}
                        >
                          {t('audioDownloading', { percent: state.progress })}
                        </span>
                      )}
                      {(state.installed || state.installedVersion) && state.downloading && (
                        <button
                          className="secondary-button"
                          type="button"
                          aria-label={t('modelCancelUpdateAction', {
                            model: `MuScriptor ${model.label}`,
                          })}
                          disabled={!native || busy}
                          onClick={() =>
                            void modelAction('management_muscriptor_cancel_download', model.id)
                          }
                        >
                          {t('cancel')}
                        </button>
                      )}
                      {!state.installed && !state.downloading && state.error && (
                        <button
                          className="secondary-button"
                          type="button"
                          disabled={!native || busy || !status.enabled || !status.supported}
                          onClick={() =>
                            state.enabled
                              ? void modelAction('management_muscriptor_reinstall', model.id)
                              : void setModel(model.id, true)
                          }
                        >
                          {t('audioRetry')}
                        </button>
                      )}
                      {(state.installed || state.installedVersion) && (
                        <DeleteDownloadButton
                          label={model.label}
                          disabled={!native || busy || state.downloading}
                          onDelete={() => void deleteModel(model.id)}
                        />
                      )}
                      <button
                        className="switch"
                        type="button"
                        role="switch"
                        aria-labelledby={id}
                        aria-describedby={`${state.recommended ? `${id}-recommended ` : ''}${id}-description ${id}-license`}
                        aria-checked={state.enabled}
                        disabled={!native || busy || !status.supported || !status.enabled}
                        onClick={() => void setModel(model.id, !state.enabled)}
                      >
                        <span />
                      </button>
                    </div>
                  </div>
                );
              })}
          </div>
        </section>
        <MobimmlPianoSettings
          native={native}
          notify={notify}
          status={pianoStatus}
          setStatus={setPianoStatus}
        />
        <h2 className="settings-divider">{t('audioAuxiliaryModels')}</h2>
        <DuetSettings native={native} notify={notify} />
        <BeatThisSettings
          native={native}
          notify={notify}
          status={beatThisStatus}
          setStatus={setBeatThisStatus}
        />
      </div>
    </section>
  );
}
