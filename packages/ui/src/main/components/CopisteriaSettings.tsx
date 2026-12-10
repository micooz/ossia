import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type { CopisteriaStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

const projectUrl = 'https://github.com/kobimusic/copisteria';

export function CopisteriaSettings({
  native,
  notify,
  status,
  setStatus,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  status: CopisteriaStatus | null;
  setStatus: (status: CopisteriaStatus) => void;
}) {
  const { t } = useI18n();
  const mounted = useRef(false);
  const modelSource =
    status?.installedSource ?? status?.targetSource ?? 'ossia-music/copisteria-onnx';
  const modelUrl = `https://huggingface.co/${modelSource}`;
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const request = useRef(0);
  const lastStatusError = useRef<string | null>(null);
  const lastDownloadError = useRef<string | null>(null);
  const lastCleanupError = useRef<string | null>(null);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    if (!native) return;
    let active = true;
    const poll = () => {
      if (busyRef.current) return;
      const id = ++request.current;
      void invoke<CopisteriaStatus>('management_copisteria_status')
        .then((next) => {
          if (active && id === request.current && !busyRef.current) {
            setStatus(next);
            lastStatusError.current = null;
          }
        })
        .catch((error) => {
          if (active && id === request.current && !busyRef.current) {
            const message = describe(error);
            if (message !== lastStatusError.current) notify(message, 'error');
            lastStatusError.current = message;
          }
        });
    };
    poll();
    const timer = window.setInterval(poll, 1000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [native, notify, setStatus]);

  useEffect(() => {
    if (status?.error && status.error !== lastDownloadError.current)
      notify(`Copisteria：${status.error} ${t('downloadSourceRetry')}`, 'error');
    lastDownloadError.current = status?.error ?? null;
    if (status?.cleanupError && status.cleanupError !== lastCleanupError.current) {
      notify(t('modelCleanupFailed', { model: 'Copisteria', error: status.cleanupError }), 'error');
    }
    lastCleanupError.current = status?.cleanupError ?? null;
  }, [status, notify, t]);

  async function action(command: string, args?: Record<string, unknown>) {
    busyRef.current = true;
    request.current++;
    setBusy(true);
    try {
      await invoke(command, args);
      const next = await invoke<CopisteriaStatus>('management_copisteria_status');
      if (mounted.current) setStatus(next);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }
  function link(url: string, label: string) {
    return (
      <a
        className="omr-docs-link audiveris-link"
        href={url}
        target="_blank"
        rel="noreferrer"
        aria-label={label}
        title={label}
        onClick={(event) => {
          if (native) {
            event.preventDefault();
            void invoke('open_external_url', { url }).catch((error) =>
              notify(describe(error), 'error'),
            );
          }
        }}
      >
        <ExternalLink aria-hidden="true" />
      </a>
    );
  }
  return (
    <section className="settings-group" aria-labelledby="copisteria-title">
      <h3 className="settings-group-title" id="copisteria-title">
        Copisteria {link(projectUrl, t('copisteriaProjectWebsite'))}
      </h3>
      <div className="settings-list">
        <div className="settings-row">
          <div className="setting-copy">
            <span className="setting-label setting-label-with-badge">
              <span id="copisteria-label">{t('copisteriaEnabled')}</span>
              <span className="setting-badge" id="copisteria-recommended">
                {t('modelRecommended')}
              </span>
            </span>
            <span className="setting-note" id="copisteria-description">
              {t(status?.descriptionKey ?? 'copisteriaDescription')}
              <br />
              {t('audioSource', { source: modelSource })} {link(modelUrl, t('audioSourceWebsite'))}
              {status && ' · '}
              {status &&
                t(status.installed ? 'audioModelSize' : 'audioDownloadSize', { size: '118 MiB' })}
              {status?.installed && ` · ${t('audioInstalled')}`}
              {status?.updateAvailable && ` · ${t('modelUpdateAvailable')}`}
              <br />
              {t('audioLicense', { license: 'Apache-2.0' })}
            </span>
            {status && !status.supported && (
              <span className="setting-note">{t('audioUnsupported')}</span>
            )}
            {status?.error && (
              <span className="setting-note" role="status">
                {status.error}
              </span>
            )}
          </div>
          <div className="omr-install-control">
            {status?.updateAvailable && !status.downloading && (
              <button
                className="secondary-button"
                type="button"
                aria-label={t('modelUpdateAction', { model: 'Copisteria' })}
                disabled={!native || busy}
                onClick={() => void action('management_copisteria_update')}
              >
                {t('omrLocalUpdate')}
              </button>
            )}
            {status?.downloading && (
              <span
                className="setting-note"
                role="progressbar"
                aria-label={t('audioDownloading', { percent: status.progress })}
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={status.progress}
              >
                {t('audioDownloading', { percent: status.progress })}
              </span>
            )}
            {status?.installed && status.downloading && (
              <button
                className="secondary-button"
                type="button"
                aria-label={t('modelCancelUpdateAction', { model: 'Copisteria' })}
                disabled={!native || busy}
                onClick={() => void action('management_copisteria_cancel')}
              >
                {t('cancel')}
              </button>
            )}
            {status &&
              !status.downloading &&
              !status.installed &&
              (status.error || status.enabled) && (
                <button
                  className="secondary-button"
                  type="button"
                  disabled={busy || !status.supported}
                  onClick={() =>
                    void action(
                      status.enabled
                        ? 'management_copisteria_reinstall'
                        : 'management_copisteria_set_enabled',
                      status.enabled ? undefined : { enabled: true },
                    )
                  }
                >
                  {t('audioRetry')}
                </button>
              )}
            {(status?.installed || status?.installedVersion) && (
              <DeleteDownloadButton
                label="Copisteria"
                disabled={busy || status.downloading}
                onDelete={() => void action('management_copisteria_delete')}
              />
            )}
            {native && !status ? (
              <span className="setting-note" role="status">
                {t('loading')}
              </span>
            ) : (
              <button
                className="switch"
                type="button"
                role="switch"
                aria-labelledby="copisteria-label"
                aria-describedby="copisteria-recommended copisteria-description"
                aria-checked={status?.enabled ?? false}
                disabled={!native || busy || !status?.supported}
                onClick={() =>
                  void action('management_copisteria_set_enabled', { enabled: !status?.enabled })
                }
              >
                <span />
              </button>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
