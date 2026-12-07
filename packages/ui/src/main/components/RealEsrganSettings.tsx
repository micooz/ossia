import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe } from '../../errors.ts';
import type { RealEsrganInstallStatus, RealEsrganVariant } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

const models: { id: RealEsrganVariant; label: string; size: string }[] = [
  { id: 'fp32', label: 'x2 FP32', size: '64 MiB' },
  { id: 'fp16', label: 'x2 FP16', size: '32 MiB' },
];

export function RealEsrganSettings({
  native,
  notify,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
}) {
  const { t } = useI18n();
  const [status, setStatus] = useState<RealEsrganInstallStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const request = useRef(0);
  const errors = useRef<Partial<Record<RealEsrganVariant, string | null>>>({});
  const statusError = useRef<string | null>(null);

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
  }, [native, notify]);

  useEffect(() => {
    if (!status) return;
    for (const item of status.models) {
      if (item.error && item.error !== errors.current[item.model]) {
        const label = models.find((model) => model.id === item.model)?.label ?? item.model;
        notify(`${label}：${item.error} ${t('downloadSourceRetry')}`, 'error');
      }
      errors.current[item.model] = item.error;
    }
  }, [status, notify, t]);

  async function change(command: string, args: Record<string, unknown>) {
    busyRef.current = true;
    request.current++;
    setBusy(true);
    try {
      await invoke(command, args);
      const next = await invoke<RealEsrganInstallStatus>('management_realesrgan_status');
      setStatus(next);
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }

  return (
    <section className="settings-group" aria-labelledby="realesrgan-title">
      <h2 className="settings-group-title" id="realesrgan-title">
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
      </h2>
      <div className="settings-list">
        <div className="settings-row">
          <div className="setting-copy">
            <span className="setting-label" id="realesrgan-label">
              {t('realesrganEnabled')}
            </span>
            <span className="setting-note" id="realesrgan-description">
              {t('realesrganDescription')}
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
                aria-labelledby="realesrgan-label"
                aria-describedby="realesrgan-description"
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
        {status?.enabled &&
          models.map((model) => {
            const item = status.models.find((entry) => entry.model === model.id);
            if (!item) return null;
            const id = `realesrgan-${model.id}`;
            return (
              <div className="settings-row" key={model.id}>
                <div className="setting-copy">
                  <span className="setting-label" id={id}>
                    {model.label}
                  </span>
                  <span className="setting-note" id={`${id}-description`}>
                    {t('audioSource', { source: 'skillsafe-ai/realesrgan-x2plus' })}{' '}
                    <a
                      className="omr-docs-link audiveris-link"
                      href="https://huggingface.co/skillsafe-ai/realesrgan-x2plus"
                      target="_blank"
                      rel="noreferrer"
                      aria-label={`${t('audioSourceWebsite')}: ${model.label}`}
                      onClick={(event) => {
                        if (native) {
                          event.preventDefault();
                          void invoke('open_external_url', {
                            url: 'https://huggingface.co/skillsafe-ai/realesrgan-x2plus',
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
                  </span>
                  <span className="setting-note" id={`${id}-license`}>
                    {t('audioLicense', { license: 'BSD-3-Clause' })}
                  </span>
                </div>
                <div className="omr-install-control">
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
                  {item.installed && (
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
                    aria-describedby={`${id}-description ${id}-license`}
                    aria-checked={item.enabled}
                    disabled={!native || busy || !status.supported}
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
