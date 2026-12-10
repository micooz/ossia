import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type { RealEsrganInstallStatus, RealEsrganVariant } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

const models: { id: RealEsrganVariant; label: string; size: string }[] = [
  { id: 'fp32', label: 'x2 FP32', size: '64 MiB' },
  { id: 'x4-fp32', label: 'x4 FP32', size: '64 MiB' },
];

export function RealEsrganSettings({
  native,
  notify,
  status,
  setStatus,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  status: RealEsrganInstallStatus | null;
  setStatus: (status: RealEsrganInstallStatus) => void;
}) {
  const { t } = useI18n();
  const mounted = useRef(false);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const request = useRef(0);
  const errors = useRef<Partial<Record<RealEsrganVariant, string | null>>>({});
  const cleanupErrors = useRef<Partial<Record<RealEsrganVariant, string | null>>>({});
  const statusError = useRef<string | null>(null);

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
      const id = ++request.current;
      void invoke<RealEsrganInstallStatus>('management_realesrgan_status')
        .then((next) => {
          if (active && id === request.current && !busyRef.current) {
            setStatus(next);
            statusError.current = null;
          }
        })
        .catch((error) => {
          const message = describe(error);
          if (active && id === request.current && message !== statusError.current)
            notify(message, 'error');
          statusError.current = message;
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
    for (const item of status.models) {
      if (item.error && item.error !== errors.current[item.model]) {
        const label = models.find((model) => model.id === item.model)?.label ?? item.model;
        notify(`${label}：${item.error} ${t('downloadSourceRetry')}`, 'error');
      }
      errors.current[item.model] = item.error;
      if (item.cleanupError && item.cleanupError !== cleanupErrors.current[item.model]) {
        const label = models.find((model) => model.id === item.model)?.label ?? item.model;
        notify(
          t('modelCleanupFailed', { model: `Real-ESRGAN ${label}`, error: item.cleanupError }),
          'error',
        );
      }
      cleanupErrors.current[item.model] = item.cleanupError;
    }
  }, [status, notify, t]);

  async function change(command: string, args: Record<string, unknown>) {
    busyRef.current = true;
    request.current++;
    setBusy(true);
    try {
      await invoke(command, args);
      const next = await invoke<RealEsrganInstallStatus>('management_realesrgan_status');
      if (mounted.current) setStatus(next);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }

  return (
    <section className="settings-group" aria-labelledby="realesrgan-title">
      <h3 className="settings-group-title" id="realesrgan-title">
        Real-ESRGAN
        <a
          className="omr-docs-link audiveris-link"
          href="https://github.com/xinntao/Real-ESRGAN"
          target="_blank"
          rel="noreferrer"
          aria-label={t('realesrganProjectWebsite')}
          title={t('realesrganProjectWebsite')}
          onClick={(event) => {
            if (native) {
              event.preventDefault();
              void invoke('open_external_url', {
                url: 'https://github.com/xinntao/Real-ESRGAN',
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
            <span className="setting-label setting-label-with-badge">
              <span id="realesrgan-label">{t('realesrganEnabled')}</span>
              <span className="setting-badge" id="realesrgan-recommended">
                {t('modelRecommended')}
              </span>
            </span>
            <span className="setting-note" id="realesrgan-description">
              {t(status?.descriptionKey ?? 'realesrganDescription')}
            </span>
            {status && !status.supported && (
              <span className="setting-note">{t('audioUnsupported')}</span>
            )}
          </div>
          <div className="omr-install-control">
            {native && !status ? (
              <span className="setting-note" role="status">
                {t('loading')}
              </span>
            ) : (
              <button
                className="switch"
                type="button"
                role="switch"
                aria-labelledby="realesrgan-label"
                aria-describedby="realesrgan-recommended realesrgan-description"
                aria-checked={status?.enabled ?? false}
                disabled={!native || busy || !status?.supported}
                onClick={() =>
                  void change('management_realesrgan_set_enabled', { enabled: !status?.enabled })
                }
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
            const item = status.models.find((entry) => entry.model === model.id);
            if (!item) return null;
            const id = `realesrgan-${model.id}`;
            const source =
              item.installedSource ?? item.targetSource ?? 'ossia-music/realesrgan-onnx';
            const modelUrl = `https://huggingface.co/${source}`;
            return (
              <div className="settings-row" key={model.id}>
                <div className="setting-copy">
                  <span className="setting-label setting-label-with-badge">
                    <span id={id}>{model.label}</span>
                    {model.id === 'fp32' && (
                      <span className="setting-badge" id={`${id}-recommended`}>
                        {t('modelRecommended')}
                      </span>
                    )}
                  </span>
                  <span className="setting-note" id={`${id}-description`}>
                    {t('realesrganScaleDescription', { scale: model.id === 'fp32' ? '2' : '4' })}
                    <br />
                    {t('audioSource', { source })}{' '}
                    <a
                      className="omr-docs-link audiveris-link"
                      href={modelUrl}
                      target="_blank"
                      rel="noreferrer"
                      aria-label={`${t('audioSourceWebsite')}: ${model.label}`}
                      onClick={(event) => {
                        if (native) {
                          event.preventDefault();
                          void invoke('open_external_url', {
                            url: modelUrl,
                          }).catch((error) => notify(describe(error), 'error'));
                        }
                      }}
                    >
                      <ExternalLink aria-hidden="true" />
                    </a>
                    {' · '}
                    {t(item.installed ? 'audioModelSize' : 'audioDownloadSize', {
                      size: model.size,
                    })}
                    {item.installed && ` · ${t('audioInstalled')}`}
                    {item.updateAvailable && ` · ${t('modelUpdateAvailable')}`}
                  </span>
                  <span className="setting-note" id={`${id}-license`}>
                    {t('audioLicense', { license: 'BSD-3-Clause' })}
                  </span>
                </div>
                <div className="omr-install-control">
                  {item.updateAvailable && !item.downloading && (
                    <button
                      className="secondary-button"
                      type="button"
                      aria-label={t('modelUpdateAction', { model: `Real-ESRGAN ${model.label}` })}
                      disabled={!native || busy}
                      onClick={() =>
                        void change('management_realesrgan_update', { model: model.id })
                      }
                    >
                      {t('omrLocalUpdate')}
                    </button>
                  )}
                  {item.waiting && (
                    <span className="setting-note" role="status">
                      {t('audioWaiting')}
                    </span>
                  )}
                  {item.downloading && !item.waiting && (
                    <span
                      className="setting-note"
                      role="progressbar"
                      aria-label={t('audioDownloading', { percent: item.progress })}
                      aria-valuemin={0}
                      aria-valuemax={100}
                      aria-valuenow={item.progress}
                    >
                      {t('audioDownloading', { percent: item.progress })}
                    </span>
                  )}
                  {(item.installed || item.installedVersion) && item.downloading && (
                    <button
                      className="secondary-button"
                      type="button"
                      aria-label={t('modelCancelUpdateAction', {
                        model: `Real-ESRGAN ${model.label}`,
                      })}
                      disabled={!native || busy}
                      onClick={() =>
                        void change('management_realesrgan_cancel', { model: model.id })
                      }
                    >
                      {t('cancel')}
                    </button>
                  )}
                  {!item.installed && !item.downloading && item.error && (
                    <button
                      className="secondary-button"
                      type="button"
                      disabled={!native || busy || !status.enabled || !status.supported}
                      onClick={() =>
                        void change('management_realesrgan_set_model', {
                          model: model.id,
                          enabled: true,
                        })
                      }
                    >
                      {t('audioRetry')}
                    </button>
                  )}
                  {(item.installed || item.installedVersion) && (
                    <DeleteDownloadButton
                      label={model.label}
                      disabled={!native || busy || item.downloading}
                      onDelete={() =>
                        void change('management_realesrgan_delete', { model: model.id })
                      }
                    />
                  )}
                  <button
                    className="switch"
                    type="button"
                    role="switch"
                    aria-labelledby={id}
                    aria-describedby={`${model.id === 'fp32' ? `${id}-recommended ` : ''}${id}-description ${id}-license`}
                    aria-checked={item.enabled}
                    disabled={!native || busy || !status.supported || !status.enabled}
                    onClick={() => {
                      if (!item.enabled) errors.current[model.id] = null;
                      void change('management_realesrgan_set_model', {
                        model: model.id,
                        enabled: !item.enabled,
                      });
                    }}
                  >
                    <span />
                  </button>
                </div>
              </div>
            );
          })}
      </div>
    </section>
  );
}
