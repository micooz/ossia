import { Settings } from 'lucide-react';
import { useId, useState, useEffect } from 'react';

import type {
  PlaybackPart,
  SampleInstrument,
  UiLanguage,
  ScoreSettings,
} from '../generated/protocol.ts';
import { useScoreAppearance } from '../hooks/ScoreAppearance.tsx';
import { useI18n } from '../i18n.tsx';
import { soundCatalog } from '../scoreAudio.ts';
import { soundNames as names, soundReasons } from '../sounds.ts';
import { compatibleBanks } from '../utils/playbackSounds.ts';
import { SharedDialog } from './SharedDialog.tsx';

const instruments = Object.keys(names) as SampleInstrument[];

/** Omit settings to show the published sounds and keep practice preferences local. */
export function ScoreSettingsDialog({
  onLanguageChange,
  settings,
  parts,
  onError,
}: {
  onLanguageChange: (language: UiLanguage) => void | Promise<unknown>;
  settings?: {
    settings: ScoreSettings | null;
    save: (partId: string, instrument: SampleInstrument | null) => Promise<void>;
  };
  parts: PlaybackPart[] | null;
  onError: (error: unknown) => void;
}) {
  const { t, language } = useI18n();
  const {
    controls: [shown, setShown],
  } = useScoreAppearance();
  const controlsId = useId();
  const [saving, setSaving] = useState(false);
  const [savingLanguage, setSavingLanguage] = useState(false);
  const [catalog, setCatalog] = useState<Awaited<ReturnType<typeof soundCatalog>>>();
  function refresh() {
    void soundCatalog().then(setCatalog).catch(onError);
  }
  useEffect(() => {
    if (!catalog) return;
    const focus = () => void soundCatalog().then(setCatalog).catch(onError);
    window.addEventListener('focus', focus);
    return () => window.removeEventListener('focus', focus);
  }, [catalog, onError]);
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
    <SharedDialog
      onOpen={settings ? refresh : undefined}
      title={t('scoreSettings')}
      triggerLabel={t('scoreSettings')}
      triggerIcon={<Settings aria-hidden="true" size={17} />}
      triggerClassName="topbar-action"
      className="score-settings-dialog"
    >
      <section className="shared-dialog-group">
        <h3>{t('appearance')}</h3>
        <div className="score-appearance-row">
          <div>
            <label htmlFor={`${controlsId}-language`}>{t('interfaceLanguage')}</label>
            <p id={`${controlsId}-language-hint`}>
              {t(settings ? 'scoreLanguageHint' : 'scoreLocalLanguageHint')}
            </p>
          </div>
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
        </div>
        <div className="score-appearance-row">
          <div>
            <label htmlFor={`${controlsId}-controls`}>{t('showScoreControls')}</label>
            <p id={controlsId}>{t('showScoreControlsHint')}</p>
          </div>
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
        </div>
      </section>
      <section className="shared-dialog-group">
        <h3>{t('scoreSettingsPlayback')}</h3>
        {!settings && !!parts?.length && (
          <p className="score-settings-install">{t('scoreSettingsInstall')}</p>
        )}
        {parts?.length && instruments.some((id) => catalog?.instruments[id]?.unavailable) ? (
          <p>{t('soundGuide')}</p>
        ) : null}
        {parts === null ? (
          <p>{t('scoreSettingsLoading')}</p>
        ) : parts.length === 0 ? (
          <p>{t('scoreSettingsEmpty')}</p>
        ) : (
          <table className="score-settings-parts">
            <thead>
              <tr>
                <th scope="col">{t('scoreSettingsPartColumn')}</th>
                <th scope="col">{t('scoreSettingsSoundColumn')}</th>
              </tr>
            </thead>
            <tbody>
              {parts.map((part, index) => {
                const choices = settings ? compatibleBanks(part.instrument) : [];
                const saved = settings?.settings?.instruments[part.id];
                return (
                  <tr key={part.id}>
                    <th scope="row">
                      <label htmlFor={`${controlsId}-${index}`}>
                        {partName(part, index)}
                        {part.name && parts.filter((other) => other.name === part.name).length > 1
                          ? ` ${parts.slice(0, index + 1).filter((other) => other.name === part.name).length}`
                          : ''}
                      </label>
                    </th>
                    <td>
                      <select
                        className="settings-select"
                        id={`${controlsId}-${index}`}
                        disabled={saving || !settings?.settings || !choices.length}
                        value={saved && choices.includes(saved) ? saved : 'auto'}
                        onChange={(event) => {
                          if (!settings) return;
                          const choice = event.currentTarget.value;
                          setSaving(true);
                          void settings
                            .save(part.id, choice === 'auto' ? null : (choice as SampleInstrument))
                            .catch(onError)
                            .finally(() => setSaving(false));
                        }}
                      >
                        <option value="auto">
                          {settings
                            ? t('scoreSettingsAuto', { instrument: label(part.instrument) })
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
      </section>
    </SharedDialog>
  );
}
