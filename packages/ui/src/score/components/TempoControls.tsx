import * as Popover from '@radix-ui/react-popover';
import * as Slider from '@radix-ui/react-slider';
import { Metronome, Minus, Plus, Play, Square, Volume1, Volume2, VolumeX } from 'lucide-react';
import { useState } from 'react';

import { useI18n } from '../../i18n.tsx';
import type { useScorePlayback } from '../hooks/useScorePlayback.ts';

type Tempo = ReturnType<typeof useScorePlayback>['tempo'];

function Rail({
  bpm = false,
  label,
  value,
  min,
  max,
  change,
}: {
  bpm?: boolean;
  label: string;
  value: number;
  min: number;
  max: number;
  change: (value: number) => void;
}) {
  return (
    <Slider.Root
      className="tempo-rail"
      min={min}
      max={max}
      value={[value]}
      onValueChange={([next]) => {
        if (next !== undefined) change(next);
      }}
    >
      <Slider.Track className="tempo-track">
        <Slider.Range />
        {min === 25 && !bpm && <i aria-hidden="true" />}
      </Slider.Track>
      <Slider.Thumb
        aria-label={label}
        aria-valuetext={value + (bpm ? ' BPM' : '%')}
        className="tempo-thumb"
      />
    </Slider.Root>
  );
}

function Adjust({
  bpm = false,
  value,
  change,
}: {
  bpm?: boolean;
  value: number;
  change: (next: number) => void;
}) {
  const { t } = useI18n();
  const [draft, setDraft] = useState<string | null>(null);
  const min = bpm ? Math.min(20, value) : 25;
  const max = bpm ? Math.max(300, value) : 200;
  const step = bpm ? 1 : 5;
  const label = t(bpm ? 'tempoBpm' : 'tempoPercent');
  const update = (n: number) => change(Math.max(min, Math.min(max, n)));
  return (
    <>
      <div className="tempo-stepper">
        <strong>{t(bpm ? 'metronome' : 'tempoTitle')}</strong>
        <button
          aria-label={label + ' · ' + t('tempoDown')}
          disabled={value <= min}
          onClick={() => update(value - step)}
        >
          <Minus size={16} />
        </button>
        <label className="tempo-value">
          <input
            inputMode="numeric"
            aria-label={label}
            value={draft ?? value}
            onFocus={(e) => e.target.select()}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') e.currentTarget.blur();
              if (e.key === 'Escape') setDraft(null);
            }}
            onBlur={() => {
              if (draft && /^\d+$/.test(draft) && Number(draft) !== value) update(Number(draft));
              setDraft(null);
            }}
          />
          <span>{bpm ? 'BPM' : '%'}</span>
        </label>
        <button
          aria-label={label + ' · ' + t('tempoUp')}
          disabled={value >= max}
          onClick={() => update(value + step)}
        >
          <Plus size={16} />
        </button>
      </div>
      <Rail bpm={bpm} label={label} min={min} max={max} value={value} change={change} />
    </>
  );
}

function VolumeControl({
  label,
  value,
  change,
}: {
  label: string;
  value: number;
  change: (value: number) => void;
}) {
  const Icon = value === 0 ? VolumeX : value > 50 ? Volume2 : Volume1;
  return (
    <div className="tempo-volume">
      <Icon size={16} aria-hidden="true" />
      <Rail label={label} value={value} min={0} max={100} change={change} />
    </div>
  );
}

function SpeedPanel({ tempo }: { tempo: Tempo }) {
  const { t } = useI18n();
  const percent = Math.round(tempo.rate * 100);
  return (
    <>
      <Adjust value={percent} change={(n) => tempo.changeRate(n / 100)} />
      <div className="tempo-presets">
        {[50, 75, 100, 125].map((n) => (
          <button key={n} aria-pressed={percent === n} onClick={() => tempo.changeRate(n / 100)}>
            {n === 100 ? t('tempoOriginal') : n + '%'}
          </button>
        ))}
      </div>
      <VolumeControl
        label={t('scoreVolume')}
        value={tempo.scoreVolume}
        change={tempo.changeScoreVolume}
      />
    </>
  );
}

function ClickPanel({ tempo }: { tempo: Tempo }) {
  const { t } = useI18n();
  const { beat, clicking, volume, linked, bpm } = tempo;
  if (!beat) return <div className="tempo-missing">{t('tempoMissing')}</div>;
  const meter = beat.dotted ? beat.count * 3 + '/8' : beat.count + '/' + beat.denominator;
  return (
    <>
      <Adjust bpm value={bpm} change={tempo.changeBpm} />
      <div className="tempo-transport">
        <span>{meter}</span>
        <div className="tempo-pulses">
          {Array.from({ length: beat.count }, (_, index) => (
            <button
              key={index}
              type="button"
              aria-label={t('tempoAccent', { beat: index + 1 })}
              aria-pressed={tempo.accents.includes(index)}
              title={t(tempo.accents.includes(index) ? 'tempoAccentOff' : 'tempoAccentOn')}
              data-active={clicking && tempo.pulse === index}
              onClick={() => tempo.toggleAccent(index)}
            />
          ))}
        </div>
        <button className="tempo-start" onClick={tempo.toggleClick} aria-keyshortcuts="M">
          {clicking ? (
            <Square size={12} fill="currentColor" />
          ) : (
            <Play size={13} fill="currentColor" />
          )}
          {t(clicking ? 'tempoStop' : 'tempoStart')}
        </button>
      </div>
      <button
        role="switch"
        className="tempo-switch"
        aria-checked={linked}
        onClick={() => tempo.changeBpm(linked ? bpm : null)}
      >
        {t('tempoFollow')}
        <span aria-hidden="true" />
      </button>
      <button
        role="switch"
        className="tempo-switch"
        aria-checked={tempo.visual}
        onClick={tempo.toggleVisual}
      >
        {t('tempoVisual')}
        <span aria-hidden="true" />
      </button>
      <VolumeControl label={t('metronomeVolume')} value={volume} change={tempo.changeVolume} />
    </>
  );
}

export function TempoControls({
  tempo,
  disabled,
  open,
  onOpenChange,
}: {
  tempo: Tempo;
  disabled: boolean;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useI18n();
  const title = t('tempoControls');
  return (
    <>
      <Popover.Root open={open && !disabled} onOpenChange={onOpenChange}>
        <Popover.Trigger asChild>
          <button
            type="button"
            className="score-feature-toggle tempo-trigger"
            aria-label={title}
            disabled={disabled}
            data-clicking={tempo.clicking}
            data-swing={tempo.clicking && tempo.swing}
            data-tooltip={tempo.beat ? t('tempoTooltip') : title}
          >
            <Metronome size={18} aria-hidden="true" />
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            className="tempo-panel"
            sideOffset={6}
            collisionPadding={10}
            aria-label={title}
            onKeyDown={(e) => {
              if (e.key !== 'Escape' && e.key.toLowerCase() !== 'm') e.stopPropagation();
            }}
          >
            <section aria-label={t('tempoTitle')}>
              <SpeedPanel tempo={tempo} />
            </section>
            <section aria-label={t('metronome')}>
              <ClickPanel tempo={tempo} />
            </section>
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
      <span className="tempo-divider" aria-hidden="true" />
    </>
  );
}
