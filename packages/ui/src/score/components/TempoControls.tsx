import * as Popover from '@radix-ui/react-popover';
import * as Slider from '@radix-ui/react-slider';
import { Metronome, Play, Square, Volume1, Volume2, VolumeX } from 'lucide-react';

import { TooltipHint } from '../../components/ui/tooltip.tsx';
import { useI18n } from '../../i18n.tsx';
import type { useScorePlayback } from '../hooks/useScorePlayback.ts';
import { TempoStepper } from './TempoStepper.tsx';

type Tempo = ReturnType<typeof useScorePlayback>['tempo'];

function VolumeControl({
  label,
  action,
  value,
  restoreValue,
  change,
}: {
  label: string;
  action: string;
  value: number;
  restoreValue: number;
  change: (value: number) => void;
}) {
  const Icon = value === 0 ? VolumeX : value > 50 ? Volume2 : Volume1;
  return (
    <div className="tempo-volume">
      <TooltipHint label={action}>
        <button
          type="button"
          aria-label={action}
          onClick={() => change(value === 0 ? restoreValue : 0)}
        >
          <Icon size={16} aria-hidden="true" />
        </button>
      </TooltipHint>
      <Slider.Root
        className="tempo-rail"
        value={[value]}
        onValueChange={([next]) => {
          if (next !== undefined) change(next);
        }}
      >
        <Slider.Track className="tempo-track">
          <Slider.Range />
        </Slider.Track>
        <Slider.Thumb aria-label={label} aria-valuetext={value + '%'} className="tempo-thumb" />
      </Slider.Root>
    </div>
  );
}

function SpeedPanel({ tempo }: { tempo: Tempo }) {
  const { t } = useI18n();
  const percent = Math.round(tempo.rate * 100);
  return (
    <>
      <TempoStepper value={percent} change={(n) => tempo.changeRate(n / 100)} />
      <div className="tempo-presets">
        {[50, 75, 100, 125].map((n) => (
          <button key={n} aria-pressed={percent === n} onClick={() => tempo.changeRate(n / 100)}>
            {n === 100 ? t('tempoOriginal') : n + '%'}
          </button>
        ))}
      </div>
      <VolumeControl
        label={t('scoreVolume')}
        action={t(tempo.scoreVolume === 0 ? 'unmuteScore' : 'muteScore')}
        value={tempo.scoreVolume}
        restoreValue={tempo.scoreVolumeBeforeMute}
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
      <TempoStepper bpm value={bpm} change={tempo.changeBpm} linked={linked} />
      <div className="tempo-transport">
        <span>{meter}</span>
        <div className="tempo-pulses">
          {Array.from({ length: beat.count }, (_, index) => (
            <TooltipHint
              key={index}
              label={t(tempo.accents.includes(index) ? 'tempoAccentOff' : 'tempoAccentOn')}
            >
              <button
                type="button"
                aria-label={t('tempoAccent', { beat: index + 1 })}
                aria-pressed={tempo.accents.includes(index)}
                data-active={clicking && tempo.pulse === index}
                onClick={() => tempo.toggleAccent(index)}
              />
            </TooltipHint>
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
        <span className="switch" aria-hidden="true">
          <span />
        </span>
      </button>
      <button
        role="switch"
        className="tempo-switch"
        aria-checked={tempo.visual}
        onClick={tempo.toggleVisual}
      >
        {t('tempoVisual')}
        <span className="switch" aria-hidden="true">
          <span />
        </span>
      </button>
      <VolumeControl
        label={t('metronomeVolume')}
        action={t(volume === 0 ? 'unmuteMetronome' : 'muteMetronome')}
        value={volume}
        restoreValue={tempo.volumeBeforeMute}
        change={tempo.changeVolume}
      />
    </>
  );
}

export function TempoControls({
  tempo,
  disabled,
  open,
  onOpenChange,
  suppressTooltip,
}: {
  tempo: Tempo;
  disabled: boolean;
  open: boolean;
  suppressTooltip: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useI18n();
  const title = t('tempoControls');
  return (
    <>
      <Popover.Root open={open && !disabled} onOpenChange={onOpenChange}>
        <Popover.Trigger asChild>
          <TooltipHint
            label={tempo.beat ? t('tempoTooltip') : title}
            side="bottom"
            suppressed={suppressTooltip}
          >
            <button
              type="button"
              className="score-feature-toggle tempo-trigger"
              aria-label={title}
              disabled={disabled}
              data-clicking={tempo.clicking}
              data-swing={tempo.clicking && tempo.swing}
            >
              <Metronome size={18} aria-hidden="true" />
            </button>
          </TooltipHint>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            className="tempo-panel"
            sideOffset={6}
            collisionPadding={10}
            aria-label={title}
            onEscapeKeyDown={(e) => {
              // Let the focused editor discard its draft before dismissing the panel.
              if (e.target instanceof HTMLInputElement) e.preventDefault();
            }}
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
