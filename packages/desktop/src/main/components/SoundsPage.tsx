import { describe } from '@ossia/viewer/errors.ts';
import { soundNames } from '@ossia/viewer/sounds.ts';
import { invoke } from '@tauri-apps/api/core';
import { ExternalLink, Play, Square } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import type { SampleInstrument, SoundAction, SoundStatus } from '../../generated/protocol.ts';
import { useI18n, type MessageKey } from '../../i18n.tsx';
import { CategoryNav } from './CategoryNav.tsx';
import { DownloadActions } from './DownloadActions.tsx';
import { formatBytes } from './ui.tsx';

// Pin the built-in piano, then order families and banks by the number of
// distinct ABC-Lakh MIDI arrangements containing them. Keep that order even
// when the native catalog arrives in a different order during a refresh.
const groups = [
  ['soundBuiltin', ['piano']],
  [
    'soundPercussion',
    ['drums', 'vibraphone', 'timpani', 'glockenspiel', 'marimba', 'tubularbells', 'xylophone'],
  ],
  ['soundStrings', ['strings', 'contrabass', 'violin', 'cello', 'viola']],
  ['soundPlucked', ['guitar', 'harp', 'ukulele']],
  ['soundWoodwinds', ['flute', 'oboe', 'clarinet', 'piccolo', 'bassoon']],
  ['soundBrass', ['trumpet', 'horn', 'trombone', 'tuba']],
  ['soundKeyboards', ['celesta']],
  ['soundTraditional', ['erhu', 'guzheng']],
] as const satisfies ReadonlyArray<readonly [MessageKey, readonly SampleInstrument[]]>;

type SoundGroup = (typeof groups)[number][0];

/** Downloaded sounds can be auditioned independently of the playback switch. */
export function SoundsPage({
  native,
  notify,
}: {
  native: boolean;
  notify: (message: string, kind?: ToastKind) => void;
}) {
  const { t } = useI18n();
  const [sounds, setSounds] = useState<SoundStatus[]>([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [playing, setPlaying] = useState<SampleInstrument | null>(null);
  const request = useRef(0);
  const audio = useRef<AudioContext | null>(null);
  const sections = useRef<Partial<Record<SoundGroup, HTMLElement | null>>>({});
  const lastErrors = useRef<Partial<Record<SampleInstrument, string | null>>>({});
  const polling = sounds.some((s) => s.downloading);
  async function refresh() {
    const generation = ++request.current;
    try {
      const result = await invoke<SoundStatus[]>('management_sounds');
      if (generation === request.current) {
        setSounds(result);
        setError('');
      }
    } catch (e) {
      if (generation === request.current) setError(describe(e));
    }
  }
  useEffect(() => {
    if (!native) return;
    void refresh();
    return () => {
      request.current++;
      void audio.current?.close();
      audio.current = null;
    };
  }, [native]);
  useEffect(() => {
    if (!polling || busy) return;
    const timer = setTimeout(() => void refresh(), 400);
    return () => clearTimeout(timer);
  }, [polling, busy, sounds]);

  useEffect(() => {
    const errors: string[] = [];
    for (const { instrument, error } of sounds) {
      if (error && lastErrors.current[instrument] !== error) {
        errors.push(`${t(soundNames[instrument])}：${error}`);
      }
      lastErrors.current[instrument] = error;
    }
    if (errors.length) notify(`${errors.join('；')} ${t('downloadSourceRetry')}`, 'error');
  }, [sounds, notify, t]);

  function stop() {
    void audio.current?.close();
    audio.current = null;
    setPlaying(null);
  }
  async function preview(instrument: SampleInstrument) {
    stop();
    if (playing === instrument) return;
    let context: AudioContext | undefined;
    try {
      context = new AudioContext();
      audio.current = context;
      setPlaying(instrument);
      await context.resume();
      const bytes = await invoke<ArrayBuffer>('management_sound_preview', { instrument });
      if (audio.current !== context) return;
      const buffer = await context.decodeAudioData(bytes);
      if (audio.current !== context) return;
      const source = context.createBufferSource();
      source.buffer = buffer;
      source.connect(context.destination);
      source.onended = () => {
        if (audio.current === context) stop();
      };
      source.start();
    } catch (e) {
      if (context && audio.current !== context) return;
      stop();
      notify(describe(e), 'error');
    }
  }
  async function change(instrument: SampleInstrument, action: SoundAction) {
    if (action === 'enable' || action === 'update') lastErrors.current[instrument] = null;
    if (action === 'delete' && playing === instrument) stop();
    setBusy(true);
    request.current++;
    try {
      await invoke('management_sound_change', { instrument, action });
    } catch (e) {
      notify(describe(e), 'error');
    } finally {
      await refresh();
      setBusy(false);
    }
  }
  function link(url: string, label: string) {
    return (
      <a
        key={url}
        className="omr-docs-link audiveris-link"
        aria-label={label}
        title={label}
        href={url}
        target="_blank"
        rel="noreferrer"
        onClick={(event) => {
          event.preventDefault();
          void invoke('open_external_url', { url }).catch((e) => notify(describe(e), 'error'));
        }}
      >
        <ExternalLink aria-hidden="true" />
      </a>
    );
  }
  const byInstrument = new Map(sounds.map((sound) => [sound.instrument, sound]));
  const visibleGroups = groups
    .map(([group, instruments]) => ({
      group,
      entries: instruments.map((id) => byInstrument.get(id)).filter((sound) => sound !== undefined),
    }))
    .filter(({ entries }) => entries.length > 0);
  const categoryItems = visibleGroups.map(({ group }) => ({ id: group, label: t(group) }));
  return (
    <section className="page-section settings-page sounds-page" aria-labelledby="sounds-title">
      <div className="page-intro">
        <h1 id="sounds-title">{t('sounds')}</h1>
        <p>{t('soundsDescription')}</p>
      </div>
      {categoryItems.length > 0 && (
        <CategoryNav
          items={categoryItems}
          sections={sections}
          label={t('sounds')}
          toolbarClassName="sounds-toolbar"
          navClassName="sounds-categories"
        />
      )}
      {error ? (
        <div role="alert">
          {error}{' '}
          <button type="button" className="secondary-button" onClick={() => void refresh()}>
            {t('soundReload')}
          </button>
        </div>
      ) : (
        !sounds.length && <span role="status">{t(native ? 'loading' : 'soundsDesktop')}</span>
      )}
      <div className="settings-groups">
        {visibleGroups.map(({ group, entries }) => (
          <section
            className="settings-group"
            key={group}
            aria-labelledby={group}
            ref={(node) => {
              sections.current[group] = node;
            }}
          >
            <h2 className="settings-group-title" id={group}>
              {t(group)}
            </h2>
            <div className="settings-list">{entries.map(renderSound)}</div>
          </section>
        ))}
      </div>
    </section>
  );

  function renderSound(sound: SoundStatus) {
    const { instrument, installed, enabled, downloading, damaged, updateAvailable } = sound;
    const name = t(soundNames[instrument]);
    const builtin = instrument === 'piano';
    const active = playing === instrument;
    const previewLabel = `${t(active ? 'soundStop' : 'soundPreview')} ${name}`;
    const PreviewIcon = active ? Square : Play;
    const firstDownload = downloading && !installed && !damaged;
    const description = `sound-${instrument}`;
    return (
      <div className="settings-row" key={instrument}>
        <div className="setting-copy">
          <span className="setting-label setting-label-with-badge">
            {name}
            <button
              type="button"
              className="sound-preview"
              disabled={!installed || busy}
              aria-label={previewLabel}
              title={previewLabel}
              onClick={() => void preview(instrument)}
            >
              <PreviewIcon size={12} fill={active ? 'currentColor' : 'none'} aria-hidden="true" />
            </button>
          </span>
          <div id={description}>
            {sound.sources.map(({ name: library, source, license, licenseUrl }) => (
              <div className="setting-note" key={source}>
                {t('audioSource', { source: library })}
                {link(source, `${t('soundSource')} ${library}`)}
                {' · '}
                {t('audioLicense', { license })}
                {link(licenseUrl, `${library} ${license}`)}
              </div>
            ))}
            {!builtin && (
              <div className="setting-note">
                {t(installed ? 'soundSize' : 'audioDownloadSize', {
                  size: formatBytes(installed ? sound.installedBytes : sound.downloadBytes),
                })}
                {installed && ` · ${t('audioInstalled')}`}
                {damaged && ` · ${t('soundDamaged')}`}
                {updateAvailable && ` · ${t('modelUpdateAvailable')}`}
              </div>
            )}
          </div>
        </div>
        <div className="omr-install-control">
          {!builtin && (
            <DownloadActions
              state={sound}
              label={name}
              disabled={busy}
              onUpdate={() => void change(instrument, 'update')}
              onCancel={() => void change(instrument, 'cancel')}
              onDelete={() => void change(instrument, 'delete')}
              onRetry={() => void change(instrument, 'enable')}
            />
          )}
          <button
            type="button"
            role="switch"
            aria-label={t('soundEnable', { name })}
            aria-describedby={description}
            aria-checked={enabled || firstDownload}
            className="switch"
            disabled={builtin || busy || (downloading && !firstDownload)}
            onClick={() =>
              void change(instrument, firstDownload ? 'cancel' : enabled ? 'disable' : 'enable')
            }
          >
            <span />
          </button>
        </div>
      </div>
    );
  }
}
