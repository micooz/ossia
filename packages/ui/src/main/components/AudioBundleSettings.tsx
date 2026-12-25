import { describe } from '@ossia/viewer/errors.ts';
import { invoke } from '@tauri-apps/api/core';
import { ExternalLink } from 'lucide-react';
import { useEffect, useRef } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import type { AudioBundleStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ModelControl } from '../hooks/useModelStatus.ts';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

const models = {
  duet: {
    name: 'DuET',
    commandPrefix: 'duet',
    projectUrl: 'https://github.com/wei-zeng98/DuET',
    license: 'CC BY-NC 4.0',
    defaultSource: 'ossia-music/duet-onnx',
  },
  dettato: {
    name: 'Dettato',
    commandPrefix: 'dettato',
    projectUrl: 'https://github.com/kobimusic/dettato',
    license: 'Apache-2.0',
    defaultSource: 'ossia-music/dettato-onnx',
  },
  scnet: {
    name: 'SCNet',
    commandPrefix: 'scnet',
    projectUrl: 'https://github.com/starrytong/SCNet',
    license: 'MIT',
    defaultSource: 'ossia-music/scnet-onnx',
  },
  transkun: {
    name: 'Transkun',
    commandPrefix: 'transkun',
    projectUrl: 'https://github.com/Yujia-Yan/Transkun',
    license: 'MIT',
    defaultSource: 'ossia-music/transkun-onnx',
  },
  basicPitch: {
    name: 'Basic Pitch',
    commandPrefix: 'basic_pitch',
    projectUrl: 'https://github.com/spotify/basic-pitch',
    license: 'Apache-2.0',
    defaultSource: 'ossia-music/basic-pitch-onnx',
  },
  rosvot: {
    name: 'ROSVOT',
    commandPrefix: 'rosvot',
    projectUrl: 'https://github.com/RickyL-2000/ROSVOT',
    license: 'MIT',
    defaultSource: 'ossia-music/rosvot-onnx',
  },
} as const;

export function AudioBundleSettings({
  model,
  native,
  notify,
  control,
}: {
  model: keyof typeof models;
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  control: ModelControl<AudioBundleStatus>;
}) {
  const { name, commandPrefix, projectUrl, license, defaultSource } = models[model];
  const { t } = useI18n();
  const { status, busy, action } = control;
  const modelSource = status?.installedSource ?? status?.targetSource ?? defaultSource;
  const modelUrl = `https://huggingface.co/${modelSource}`;
  const lastDownloadError = useRef<string | null>(null);
  const lastCleanupError = useRef<string | null>(null);

  useEffect(() => {
    if (!status) return;
    if (status.error && status.error !== lastDownloadError.current) {
      notify(`${name}：${status.error} ${t('downloadSourceRetry')}`, 'error');
    }
    lastDownloadError.current = status.error;
    if (status.cleanupError && status.cleanupError !== lastCleanupError.current) {
      notify(t('modelCleanupFailed', { model: name, error: status.cleanupError }), 'error');
    }
    lastCleanupError.current = status.cleanupError;
  }, [status, notify, t, name]);

  return (
    <section className="settings-group" aria-labelledby={`${model}-title`}>
      <h3 className="settings-group-title" id={`${model}-title`}>
        {name}
        <a
          className="omr-docs-link audiveris-link"
          href={projectUrl}
          target="_blank"
          rel="noreferrer"
          aria-label={t(`${model}ProjectWebsite`)}
          title={t(`${model}ProjectWebsite`)}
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
              <span id={`${model}-label`}>{t(`${model}Enabled`)}</span>
              {status?.recommended && (
                <span className="setting-badge" id={`${model}-recommended`}>
                  {t('modelRecommended')}
                </span>
              )}
            </span>
            <span className="setting-note" id={`${model}-description`}>
              {t(status?.descriptionKey ?? `${model}Description`)}
              <br />
              {t('audioSource', { source: modelSource })}
              <a
                className="omr-docs-link audiveris-link"
                href={modelUrl}
                target="_blank"
                rel="noreferrer"
                aria-label={`${t('audioSourceWebsite')}: ${name}`}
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
                    status.sizeBytes < 1048576
                      ? `${Math.max(1, Math.round(status.sizeBytes / 1024))} KiB`
                      : `${Math.round(status.sizeBytes / 1048576)} MiB`,
                })}
              {status?.installed && ` · ${t('audioInstalled')}`}
              {status?.updateAvailable && ` · ${t('modelUpdateAvailable')}`}
              <br />
              {t('audioLicense', { license })}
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
                aria-label={t('modelUpdateAction', { model: name })}
                disabled={!native || busy}
                onClick={() => void action(`management_${commandPrefix}_update`)}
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
                aria-label={t('modelCancelUpdateAction', { model: name })}
                disabled={!native || busy}
                onClick={() => void action(`management_${commandPrefix}_cancel`)}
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
                  void action(`management_${commandPrefix}_set_enabled`, { enabled: true })
                }
              >
                {t('audioRetry')}
              </button>
            )}
            {(status?.installed || status?.installedVersion) && (
              <DeleteDownloadButton
                label={name}
                disabled={busy || status.downloading}
                onDelete={() => void action(`management_${commandPrefix}_delete`)}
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
                aria-labelledby={`${model}-label`}
                aria-describedby={`${status?.recommended ? `${model}-recommended ` : ''}${model}-description`}
                aria-checked={status?.enabled ?? false}
                disabled={!native || busy || !status?.supported}
                onClick={() =>
                  void action(`management_${commandPrefix}_set_enabled`, {
                    enabled: !status?.enabled,
                  })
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
