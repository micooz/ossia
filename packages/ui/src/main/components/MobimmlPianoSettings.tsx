import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { describe } from '../../errors.ts';
import type { MobimmlPianoStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

const modelUrl = 'https://huggingface.co/ossia-music/piano-transcription-onnx';
const projectUrl = 'https://github.com/bytedance/piano_transcription';

export function MobimmlPianoSettings({
  native,
  notify,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
}) {
  const { t } = useI18n();
  const [status, setStatus] = useState<MobimmlPianoStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const requestId = useRef(0);
  const lastError = useRef<string | null>(null);
  const lastDownloadError = useRef<string | null>(null);
  const refresh = useCallback(async () => {
    const next = await invoke<MobimmlPianoStatus>('management_mobimml_piano_status');
    setStatus(next);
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
  }, [native, notify]);
  useEffect(() => {
    if (!status) return;
    if (status.error && status.error !== lastDownloadError.current) {
      notify(
        `Piano Transcription (ByteDance)：${status.error} ${t('downloadSourceRetry')}`,
        'error',
      );
    }
    lastDownloadError.current = status.error;
  }, [status, notify, t]);
  async function action(command: string, args?: Record<string, unknown>) {
    busyRef.current = true;
    requestId.current++;
    setBusy(true);
    try {
      await invoke(command, args);
      await refresh();
    } catch (error) {
      notify(describe(error), 'error');
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }
  return (
    <section className="settings-group" aria-labelledby="mobimml-piano-title">
      <h2 className="settings-group-title" id="mobimml-piano-title">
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
      </h2>
      <div className="settings-list">
        <div className="settings-row">
          <div className="setting-copy">
            <span className="setting-label" id="mobimml-piano-label">
              {t('mobimmlPianoEnabled')}
            </span>
            <span className="setting-note" id="mobimml-piano-description">
              {t('mobimmlPianoDescription')}
              <br />
              {t('audioSource', { source: 'ossia-music/piano-transcription-onnx' })}{' '}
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
              {' · '}
              {t(status?.installed ? 'audioModelSize' : 'audioDownloadSize', { size: '147 MiB' })}
              {status?.installed && ` · ${t('audioInstalled')}`}
              <br />
              {t('audioLicense', { license: 'CC BY 4.0' })}
            </span>
            {status && !status.supported && (
              <span className="setting-note">{t('audioUnsupported')}</span>
            )}
          </div>
          <div className="omr-install-control">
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
            {status?.installed && (
              <DeleteDownloadButton
                label="Piano Transcription (ByteDance)"
                disabled={busy || status.downloading}
                onDelete={() => void action('management_mobimml_piano_delete')}
              />
            )}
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
          </div>
        </div>
      </div>
    </section>
  );
}
