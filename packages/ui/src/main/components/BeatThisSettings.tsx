import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type { BeatThisStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

const projectUrl = 'https://github.com/CPJKU/beat_this';

export function BeatThisSettings({
  native,
  notify,
  status,
  setStatus,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  status: BeatThisStatus | null;
  setStatus: (status: BeatThisStatus) => void;
}) {
  const { t } = useI18n();
  const mounted = useRef(false);
  const modelSource =
    status?.installedSource ?? status?.targetSource ?? 'ossia-music/beat-this-onnx';
  const modelUrl = `https://huggingface.co/${modelSource}`;
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const requestId = useRef(0);
  const lastError = useRef<string | null>(null);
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
      const request = ++requestId.current;
      void invoke<BeatThisStatus>('management_beat_this_status')
        .then((s) => {
          if (active && request === requestId.current && !busyRef.current) {
            setStatus(s);
            lastError.current = null;
          }
        })
        .catch((error) => {
          if (active && request === requestId.current && !busyRef.current) {
            const message = describe(error);
            if (message !== lastError.current) notify(message, 'error');
            lastError.current = message;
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
    if (!status) return;
    if (status.error && status.error !== lastDownloadError.current) {
      notify(`Beat This!：${status.error} ${t('downloadSourceRetry')}`, 'error');
    }
    lastDownloadError.current = status.error;
    if (status.cleanupError && status.cleanupError !== lastCleanupError.current) {
      notify(t('modelCleanupFailed', { model: 'Beat This!', error: status.cleanupError }), 'error');
    }
    lastCleanupError.current = status.cleanupError;
  }, [status, notify, t]);
  async function action(command: string, args?: Record<string, unknown>) {
    busyRef.current = true;
    requestId.current++;
    setBusy(true);
    try {
      await invoke(command, args);
      const next = await invoke<BeatThisStatus>('management_beat_this_status');
      if (mounted.current) setStatus(next);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }
  return (
    <section className="settings-group" aria-labelledby="beat-this-title">
      <h3 className="settings-group-title" id="beat-this-title">
        Beat This!
        <a
          className="omr-docs-link audiveris-link"
          href={projectUrl}
          target="_blank"
          rel="noreferrer"
          aria-label={t('beatThisProjectWebsite')}
          title={t('beatThisProjectWebsite')}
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
              <span id="beat-this-label">{t('beatThisEnabled')}</span>
              {status?.recommended && (
                <span className="setting-badge" id="beat-this-recommended">
                  {t('modelRecommended')}
                </span>
              )}
            </span>
            <span className="setting-note" id="beat-this-description">
              {t(status?.descriptionKey ?? 'beatThisDescription')}
              <br />
              {t('audioSource', { source: modelSource })}{' '}
              <a
                className="omr-docs-link audiveris-link"
                href={modelUrl}
                target="_blank"
                rel="noreferrer"
                aria-label={`${t('audioSourceWebsite')}: Beat This!`}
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
                t(status.installed ? 'audioModelSize' : 'audioDownloadSize', { size: '84 MiB' })}
              {status?.installed && ` · ${t('audioInstalled')}`}
              {status?.updateAvailable && ` · ${t('modelUpdateAvailable')}`}
              <br />
              {t('audioLicense', { license: 'MIT' })}
            </span>
            {status && !status.supported && (
              <span className="setting-note">{t('audioUnsupported')}</span>
            )}
          </div>
          <div className="omr-install-control">
            {status?.updateAvailable && !status.downloading && (
              <button
                className="secondary-button"
                type="button"
                aria-label={t('modelUpdateAction', { model: 'Beat This!' })}
                disabled={!native || busy}
                onClick={() => void action('management_beat_this_update')}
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
                aria-label={t('modelCancelUpdateAction', { model: 'Beat This!' })}
                disabled={!native || busy}
                onClick={() => void action('management_beat_this_cancel')}
              >
                {t('cancel')}
              </button>
            )}
            {status && !status.installed && !status.downloading && status.error && (
              <button
                className="secondary-button"
                type="button"
                disabled={!native || busy || !status.supported}
                onClick={() => void action('management_beat_this_set_enabled', { enabled: true })}
              >
                {t('audioRetry')}
              </button>
            )}
            {(status?.installed || status?.installedVersion) && (
              <DeleteDownloadButton
                label="Beat This!"
                disabled={busy || status.downloading}
                onDelete={() => void action('management_beat_this_delete')}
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
                aria-labelledby="beat-this-label"
                aria-describedby={`${status?.recommended ? 'beat-this-recommended ' : ''}beat-this-description`}
                aria-checked={status?.enabled ?? false}
                disabled={!native || busy || !status?.supported}
                onClick={() =>
                  void action('management_beat_this_set_enabled', { enabled: !status?.enabled })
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
