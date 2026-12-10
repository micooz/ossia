import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe, describeModelError } from '../../errors.ts';
import type { MobimmlPianoStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

const projectUrl = 'https://github.com/bytedance/piano_transcription';

export function MobimmlPianoSettings({
  native,
  notify,
  status,
  setStatus,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  status: MobimmlPianoStatus | null;
  setStatus: (status: MobimmlPianoStatus) => void;
}) {
  const { t } = useI18n();
  const mounted = useRef(false);
  const modelSource =
    status?.installedSource ?? status?.targetSource ?? 'ossia-music/piano-transcription-onnx';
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
      void invoke<MobimmlPianoStatus>('management_mobimml_piano_status')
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
      notify(
        `Piano Transcription (ByteDance)：${status.error} ${t('downloadSourceRetry')}`,
        'error',
      );
    }
    lastDownloadError.current = status.error;
    if (status.cleanupError && status.cleanupError !== lastCleanupError.current) {
      notify(
        t('modelCleanupFailed', {
          model: 'Piano Transcription (ByteDance)',
          error: status.cleanupError,
        }),
        'error',
      );
    }
    lastCleanupError.current = status.cleanupError;
  }, [status, notify, t]);
  async function action(command: string, args?: Record<string, unknown>) {
    busyRef.current = true;
    requestId.current++;
    setBusy(true);
    try {
      await invoke(command, args);
      const next = await invoke<MobimmlPianoStatus>('management_mobimml_piano_status');
      if (mounted.current) setStatus(next);
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }
  return (
    <section className="settings-group" aria-labelledby="mobimml-piano-title">
      <h3 className="settings-group-title" id="mobimml-piano-title">
        Piano Transcription (ByteDance)
        <a
          className="omr-docs-link audiveris-link"
          href={projectUrl}
          target="_blank"
          rel="noreferrer"
          aria-label={t('mobimmlPianoProjectWebsite')}
          title={t('mobimmlPianoProjectWebsite')}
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
            <span className="setting-label" id="mobimml-piano-label">
              {t('mobimmlPianoEnabled')}
            </span>
            <span className="setting-note" id="mobimml-piano-description">
              {t(status?.descriptionKey ?? 'mobimmlPianoDescription')}
              <br />
              {t('audioSource', { source: modelSource })}{' '}
              <a
                className="omr-docs-link audiveris-link"
                href={modelUrl}
                target="_blank"
                rel="noreferrer"
                aria-label={`${t('audioSourceWebsite')}: Piano Transcription (ByteDance)`}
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
                t(status.installed ? 'audioModelSize' : 'audioDownloadSize', { size: '147 MiB' })}
              {status?.installed && ` · ${t('audioInstalled')}`}
              {status?.updateAvailable && ` · ${t('modelUpdateAvailable')}`}
              <br />
              {t('audioLicense', { license: 'CC BY 4.0' })}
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
                aria-label={t('modelUpdateAction', { model: 'Piano Transcription (ByteDance)' })}
                disabled={!native || busy}
                onClick={() => void action('management_mobimml_piano_update')}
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
                aria-label={t('modelCancelUpdateAction', {
                  model: 'Piano Transcription (ByteDance)',
                })}
                disabled={!native || busy}
                onClick={() => void action('management_mobimml_piano_cancel')}
              >
                {t('cancel')}
              </button>
            )}
            {status && !status.installed && !status.downloading && status.error && (
              <button
                className="secondary-button"
                type="button"
                disabled={!native || busy || !status.supported}
                onClick={() =>
                  void action('management_mobimml_piano_set_enabled', { enabled: true })
                }
              >
                {t('audioRetry')}
              </button>
            )}
            {(status?.installed || status?.installedVersion) && (
              <DeleteDownloadButton
                label="Piano Transcription (ByteDance)"
                disabled={busy || status.downloading}
                onDelete={() => void action('management_mobimml_piano_delete')}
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
                aria-labelledby="mobimml-piano-label"
                aria-describedby="mobimml-piano-description"
                aria-checked={status?.enabled ?? false}
                disabled={!native || busy || !status?.supported}
                onClick={() =>
                  void action('management_mobimml_piano_set_enabled', { enabled: !status?.enabled })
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
