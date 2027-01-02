import * as Popover from '@radix-ui/react-popover';
import { Info, Settings, X } from 'lucide-react';
import {
  type ReactNode,
  createContext,
  useContext,
  useId,
  useState,
  useEffect,
  useMemo,
} from 'react';

import { reverbPresets, type Reverb } from '../generated/protocol.ts';
import type {
  PlaybackNote,
  PlaybackPart,
  SampleInstrument,
  UiLanguage,
  ScoreSettings,
} from '../generated/protocol.ts';
import { useScoreAppearance } from '../hooks/ScoreAppearance.tsx';
import type { PublishedReverb } from '../hooks/usePublishedReverb.ts';
import { useI18n } from '../i18n.tsx';
import { soundCatalog } from '../scoreAudio.ts';
import { soundNames as names, soundReasons } from '../sounds.ts';
import { compatibleBanks, playbackInstrument } from '../utils/playbackSounds.ts';
import { Button } from './ui/button.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

/** A single edit to the current score’s playback settings. */
export type ScoreSettingChange =
  | { partId: string; value: SampleInstrument | null }
  | { reverb: Reverb | undefined };

/** The toolbar owns visibility when the gear moves into or out of overflow. */
export const SettingsPanelContext = createContext<{
  open: boolean;
  setOpen: (value: boolean) => void;
} | null>(null);

const instruments = Object.keys(names) as SampleInstrument[];

/** Published scores allow local reverb while keeping instrument assignments read-only. */
export function ScoreSettingsPanel({
  onLanguageChange,
  settings,
  publishedReverb,
  parts,
  onError,
}: {
  onLanguageChange?: (language: UiLanguage) => void | Promise<unknown>;
  publishedReverb?: PublishedReverb;
  settings?: {
    settings: ScoreSettings | null;
    /** Hosts with on-demand samples manage their own catalog and report download state. */
    download?: { hint: string; reverbHint: string; status: ReactNode };
    notes: PlaybackNote[] | undefined;
    save: (change: ScoreSettingChange) => Promise<void>;
  };
  parts: PlaybackPart[] | null;
  onError: (error: unknown) => void;
}) {
  const { t, language } = useI18n();
  const {
    controls: [shown, setShown],
  } = useScoreAppearance();
  const controlsId = useId();
  const { open, setOpen } = useContext(SettingsPanelContext)!;
  const [showHints, setShowHints] = useState(false);
  const [saving, setSaving] = useState(false);
  const [savingLanguage, setSavingLanguage] = useState(false);
  const [catalog, setCatalog] = useState<Awaited<ReturnType<typeof soundCatalog>>>();
  const useCatalog = !!settings && !settings.download;
  useEffect(() => {
    if (!open || !useCatalog) return;
    const refresh = () => void soundCatalog().then(setCatalog).catch(onError);
    refresh();
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  }, [open, useCatalog, onError]);
  const notes = settings?.notes;
  const savedSettings = settings?.settings;
  const unavailableByPart = useMemo(() => {
    const missing = new Map<string, SampleInstrument>();
    if (!open || !catalog || !notes || !savedSettings) return missing;
    // A part can change instruments after its first note.
    for (const note of notes) {
      if (missing.has(note.partId)) continue;
      const id = playbackInstrument(note.instrument, note.partId, savedSettings);
      if (catalog.instruments[id]?.unavailable) missing.set(note.partId, id);
    }
    return missing;
  }, [open, catalog, notes, savedSettings]);
  function label(id: SampleInstrument) {
    const reason = catalog?.instruments[id]?.unavailable;
    return t(names[id]) + (reason ? ' · ' + t(soundReasons[reason]) : '');
  }
  const partName = (part: PlaybackPart, index: number) => {
    const instrument = instruments.find((value) => value === part.name.toLowerCase());
    return instrument
      ? t(names[instrument])
      : part.name || t('scoreSettingsPart', { number: index + 1 });
  };
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <TooltipHint label={t('scoreSettings')} side="bottom" suppressed={open}>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="topbar-action"
            aria-label={t('scoreSettings')}
          >
            <Settings aria-hidden="true" size={17} />
          </Button>
        </TooltipHint>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          className="score-settings-panel"
          align="end"
          sideOffset={8}
          collisionPadding={10}
          aria-labelledby={`${controlsId}-title`}
        >
          <div className="shared-dialog-header">
            <h2 id={`${controlsId}-title`}>{t('scoreSettings')}</h2>
            <TooltipHint label={t('scoreSettingsHints')} side="bottom">
              <button
                type="button"
                className="shared-dialog-close"
                aria-label={t('scoreSettingsHints')}
                aria-pressed={showHints}
                onClick={() => setShowHints(!showHints)}
              >
                <Info aria-hidden="true" size={16} />
              </button>
            </TooltipHint>
            <Popover.Close aria-label={t('close')} className="shared-dialog-close">
              <X aria-hidden="true" size={16} />
            </Popover.Close>
          </div>
          <div className="score-settings-body ui-scrollbar">
            <section className="shared-dialog-group">
              <h3>{t('scoreSettingsPlayback')}</h3>
              {(settings || publishedReverb) && !!parts?.length && (
                <div className="score-appearance-row">
                  <label htmlFor={`${controlsId}-reverb`}>{t('reverb')}</label>
                  <select
                    id={`${controlsId}-reverb`}
                    className="settings-select"
                    aria-describedby={`${controlsId}-reverb-hint`}
                    disabled={saving || (!!settings && !settings.settings)}
                    value={settings?.settings?.reverb ?? publishedReverb?.value ?? 'off'}
                    onChange={(event) => {
                      const value = event.currentTarget.value;
                      const reverb = reverbPresets.find(([id]) => id === value)?.[0];
                      if (!settings) return publishedReverb?.set(reverb);
                      setSaving(true);
                      void settings
                        .save({ reverb })
                        .catch(onError)
                        .finally(() => setSaving(false));
                    }}
                  >
                    <option value="off">{t('reverbOff')}</option>
                    {reverbPresets.map(([id]) => (
                      <option key={id} value={id}>
                        {t(id)}
                      </option>
                    ))}
                  </select>
                  <p hidden={!showHints} id={`${controlsId}-reverb-hint`}>
                    {settings?.download?.reverbHint ??
                      t(publishedReverb ? 'publishedReverbHint' : 'reverbHint')}
                  </p>
                </div>
              )}
              {parts === null ? (
                <p>{t('scoreSettingsLoading')}</p>
              ) : parts.length === 0 ? (
                <p>{t('scoreSettingsEmpty')}</p>
              ) : (
                <table className="score-settings-parts">
                  {parts.length > 1 && (
                    <thead>
                      <tr>
                        <th scope="col">{t('scoreSettingsPartColumn')}</th>
                        <th scope="col">{t('scoreSettingsSoundColumn')}</th>
                      </tr>
                    </thead>
                  )}
                  <tbody>
                    {parts.map((part, index) => {
                      const choices = settings ? compatibleBanks(part.instrument) : [];
                      const saved = settings?.settings?.instruments[part.id];
                      const selected = saved && choices.includes(saved) ? saved : 'auto';
                      const unavailable = unavailableByPart.get(part.id);
                      const automatic =
                        selected === 'auto' && unavailable ? unavailable : part.instrument;
                      return (
                        <tr key={part.id}>
                          <th scope="row">
                            <label htmlFor={`${controlsId}-${index}`}>
                              {parts.length === 1 ? t('instrumentSound') : partName(part, index)}
                              {part.name &&
                              parts.filter((other) => other.name === part.name).length > 1
                                ? ` ${parts.slice(0, index + 1).filter((other) => other.name === part.name).length}`
                                : ''}
                            </label>
                          </th>
                          <td>
                            <select
                              className="settings-select"
                              id={`${controlsId}-${index}`}
                              aria-invalid={!!unavailable}
                              aria-describedby={`${controlsId}-sound-hint`}
                              disabled={saving || !settings?.settings || !choices.length}
                              value={selected}
                              onChange={(event) => {
                                if (!settings) return;
                                const choice = event.currentTarget.value;
                                setSaving(true);
                                void settings
                                  .save({
                                    partId: part.id,
                                    value: choice === 'auto' ? null : (choice as SampleInstrument),
                                  })
                                  .catch(onError)
                                  .finally(() => setSaving(false));
                              }}
                            >
                              <option value="auto">
                                {settings
                                  ? t('scoreSettingsAuto', { instrument: label(automatic) })
                                  : label(part.instrument)}
                              </option>
                              {choices.map((instrument) => (
                                <option key={instrument} value={instrument}>
                                  {label(instrument)}
                                </option>
                              ))}
                            </select>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              )}
              {!!parts?.length && (
                <p
                  hidden={!showHints}
                  id={`${controlsId}-sound-hint`}
                  className="score-settings-install"
                >
                  {settings?.download?.hint ?? t(settings ? 'soundGuide' : 'scoreSettingsInstall')}
                </p>
              )}
              {settings?.download?.status}
            </section>
            <section className="shared-dialog-group">
              <h3>{t('appearance')}</h3>
              {onLanguageChange && (
                <div className="score-appearance-row">
                  <label htmlFor={`${controlsId}-language`}>{t('interfaceLanguage')}</label>
                  <select
                    aria-describedby={`${controlsId}-language-hint`}
                    className="settings-select"
                    id={`${controlsId}-language`}
                    value={language}
                    disabled={savingLanguage}
                    onChange={(event) => {
                      const next = event.currentTarget.value as UiLanguage;
                      setSavingLanguage(true);
                      void Promise.resolve()
                        .then(() => onLanguageChange(next))
                        .catch(onError)
                        .finally(() => setSavingLanguage(false));
                    }}
                  >
                    <option value="en-US">English</option>
                    <option value="zh-CN">简体中文</option>
                  </select>
                  <p hidden={!showHints} id={`${controlsId}-language-hint`}>
                    {t(settings ? 'scoreLanguageHint' : 'scoreLocalLanguageHint')}
                  </p>
                </div>
              )}
              <div className="score-appearance-row score-controls-row">
                <label htmlFor={`${controlsId}-controls`}>{t('showScoreControls')}</label>
                <button
                  type="button"
                  id={`${controlsId}-controls`}
                  role="switch"
                  aria-checked={shown}
                  className="score-settings-controls"
                  aria-describedby={controlsId}
                  onClick={() => setShown(!shown)}
                >
                  <span className="switch" aria-hidden="true">
                    <span />
                  </span>
                </button>
                <p hidden={!showHints} id={controlsId}>
                  {t('showScoreControlsHint')}
                </p>
              </div>
            </section>
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
