import { describe } from '@ossia/viewer/errors.ts';
import { invoke } from '@tauri-apps/api/core';
import { Box, ExternalLink, Puzzle } from 'lucide-react';
import { useEffect, useRef } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import type {
  BeatThisStatus,
  AudioBundleStatus,
  MobimmlPianoStatus,
  MuscriptorInstallStatus,
  MuscriptorVariant,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { ModelControl } from '../hooks/useModelStatus.ts';
import { AudioBundleSettings } from './AudioBundleSettings.tsx';
import { BeatThisSettings } from './BeatThisSettings.tsx';
import { DownloadActions } from './DownloadActions.tsx';
import { MobimmlPianoSettings } from './MobimmlPianoSettings.tsx';

const projectUrl = 'https://github.com/muscriptor/muscriptor';
const issuesUrl = 'https://github.com/micooz/ossia/issues';
const models: { id: MuscriptorVariant; label: string; size: string; source: string }[] = [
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
  {
    id: 'small-fp32',
    label: 'Small FP32',
    size: '393 MiB',
    source: 'ossia-music/muscriptor-onnx',
  },
];

export function AudioSettingsPage({
  native,
  notify,
  muscriptor,
  piano,
  duet,
  dettato,
  scnet,
  transkun,
  basicPitch,
  rosvot,
  beatThis,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
  muscriptor: ModelControl<MuscriptorInstallStatus>;
  piano: ModelControl<MobimmlPianoStatus>;
  duet: ModelControl<AudioBundleStatus>;
  dettato: ModelControl<AudioBundleStatus>;
  scnet: ModelControl<AudioBundleStatus>;
  transkun: ModelControl<AudioBundleStatus>;
  basicPitch: ModelControl<AudioBundleStatus>;
  rosvot: ModelControl<AudioBundleStatus>;
  beatThis: ModelControl<BeatThisStatus>;
}) {
  const { t } = useI18n();
  const { status, busy, action } = muscriptor;
  const lastModelErrors = useRef<Partial<Record<MuscriptorVariant, string | null>>>({});
  const lastCleanupErrors = useRef<Partial<Record<MuscriptorVariant, string | null>>>({});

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

  function setModel(model: MuscriptorVariant, enabled: boolean) {
    if (enabled) lastModelErrors.current[model] = null;
    return action('management_muscriptor_set_model', { model, enabled });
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
        <h2 className="settings-divider">
          <Box aria-hidden="true" />
          {t('audioTranscriptionModels')}
        </h2>
        <AudioBundleSettings model="dettato" native={native} notify={notify} control={dettato} />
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
                    onClick={() =>
                      void action('management_muscriptor_set_enabled', {
                        enabled: !status?.enabled,
                      })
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
                        {t('audioSource', { source })}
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
                      <DownloadActions
                        state={state}
                        label={model.label}
                        updateLabel={`MuScriptor ${model.label}`}
                        disabled={!native || busy}
                        retryDisabled={!status.enabled || !status.supported}
                        onUpdate={() =>
                          void action('management_muscriptor_update', { model: model.id })
                        }
                        onCancel={() =>
                          void action('management_muscriptor_cancel_download', { model: model.id })
                        }
                        onDelete={() =>
                          void action('management_muscriptor_delete', { model: model.id })
                        }
                        onRetry={() =>
                          state.enabled
                            ? void action('management_muscriptor_reinstall', { model: model.id })
                            : void setModel(model.id, true)
                        }
                      />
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
        <AudioBundleSettings model="transkun" native={native} notify={notify} control={transkun} />
        <MobimmlPianoSettings native={native} notify={notify} control={piano} />
        <AudioBundleSettings
          model="basicPitch"
          native={native}
          notify={notify}
          control={basicPitch}
        />
        <AudioBundleSettings model="rosvot" native={native} notify={notify} control={rosvot} />
        <h2 className="settings-divider">
          <Puzzle aria-hidden="true" />
          {t('audioAuxiliaryModels')}
        </h2>
        <AudioBundleSettings model="duet" native={native} notify={notify} control={duet} />
        <AudioBundleSettings model="scnet" native={native} notify={notify} control={scnet} />
        <BeatThisSettings native={native} notify={notify} control={beatThis} />
      </div>
    </section>
  );
}
