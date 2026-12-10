import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type { HomrStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';
import { formatBytes } from './ui.tsx';

const modelUrl = 'https://github.com/liebharc/homr/releases/tag/onnx_checkpoints';

export function HomrSettings({
  native,
  notify,
  status,
  setStatus,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  status: HomrStatus | null;
  setStatus: (status: HomrStatus) => void;
}) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const mounted = useRef(false);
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
      void invoke<HomrStatus>('management_homr_status')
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
    if (status?.error && status.error !== lastDownloadError.current) {
      notify(`homr：${status.error} ${t('downloadSourceRetry')}`, 'error');
    }
    lastDownloadError.current = status?.error ?? null;
    if (status?.cleanupError && status.cleanupError !== lastCleanupError.current) {
      notify(t('modelCleanupFailed', { model: 'homr', error: status.cleanupError }), 'error');
    }
    lastCleanupError.current = status?.cleanupError ?? null;
  }, [status, notify, t]);

  async function action(command: string, args?: Record<string, unknown>) {
    busyRef.current = true;
    request.current++;
    setBusy(true);
    try {
      await invoke(command, args);
      const next = await invoke<HomrStatus>('management_homr_status');
      if (mounted.current) setStatus(next);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    } finally {
      busyRef.current = false;
      if (mounted.current) setBusy(false);
    }
  }

  return (
    <section className="settings-group" aria-labelledby="homr-title">
      <h3 className="settings-group-title" id="homr-title">
        homr{' '}
        <a
          className="omr-docs-link audiveris-link"
          href="https://github.com/liebharc/homr"
          target="_blank"
          rel="noreferrer"
          aria-label={t('homrProjectWebsite')}
          title={t('homrProjectWebsite')}
          onClick={(event) => {
            if (native) {
              event.preventDefault();
              void invoke('open_external_url', { url: 'https://github.com/liebharc/homr' }).catch(
                (error) => notify(describe(error), 'error'),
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
            <span className="setting-label" id="homr-label">
              {t('homrEnabled')}
            </span>
            <span className="setting-note" id="homr-description">
              {t(status?.descriptionKey ?? 'homrDescription')}
              <br />
              {t('audioSource', { source: 'liebharc/homr' })}{' '}
              <a
                className="omr-docs-link audiveris-link"
                href={modelUrl}
                target="_blank"
                rel="noreferrer"
                aria-label={`${t('audioSourceWebsite')}: homr`}
                title={t('audioSourceWebsite')}
                onClick={(event) => {
                  if (native) {
                    event.preventDefault();
                    void invoke('open_external_url', { url: modelUrl }).catch((error) =>
                      notify(describe(error), 'error'),
                    );
                  }
                }}
              >
                <ExternalLink aria-hidden="true" />
              </a>
              {status && ' · '}
              {status &&
                t(status.installed ? 'audioModelSize' : 'audioDownloadSize', {
                  size:
                    status.installed && status.installedSize != null
                      ? formatBytes(status.installedSize)
                      : formatBytes(status.downloadSize ?? 139_320_462),
                })}
              {status?.installed && ` · ${t('audioInstalled')}`}
              {status?.updateAvailable && ` · ${t('modelUpdateAvailable')}`}
              <br />
              {t('audioLicense', { license: 'AGPL-3.0 / CC BY-SA 4.0' })}
            </span>
            {status && !status.supported && (
              <span className="setting-note">{t('homrUnsupported')}</span>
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
                aria-label={t('modelUpdateAction', { model: 'homr' })}
                disabled={!native || busy}
                onClick={() => void action('management_homr_update')}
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
            {status?.downloading && (status.installed || status.installedVersion) && (
              <button
                className="secondary-button"
                type="button"
                aria-label={t('modelCancelUpdateAction', { model: 'homr' })}
                disabled={!native || busy}
                onClick={() => void action('management_homr_cancel')}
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
                      status.enabled ? 'management_homr_reinstall' : 'management_homr_set_enabled',
                      status.enabled ? undefined : { enabled: true },
                    )
                  }
                >
                  {t('audioRetry')}
                </button>
              )}
            {(status?.installed || status?.installedVersion) && (
              <DeleteDownloadButton
                label="homr"
                disabled={busy || status.downloading}
                onDelete={() => void action('management_homr_delete')}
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
                aria-labelledby="homr-label"
                aria-describedby="homr-description"
                aria-checked={status?.enabled ?? false}
                disabled={!native || busy || !status?.supported}
                onClick={() =>
                  void action('management_homr_set_enabled', { enabled: !status?.enabled })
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
