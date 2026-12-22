import { Minus, Plus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';

import { TooltipHint } from '../../components/ui/tooltip.tsx';
import { useI18n } from '../../i18n.tsx';
import { usePreventStylusHandwriting } from '../hooks/usePreventStylusHandwriting.ts';

function StepButton({
  delta,
  value,
  label,
  disabled,
  update,
}: {
  delta: number;
  value: number;
  label: string;
  disabled: boolean;
  update: (next: number) => void;
}) {
  const Icon = delta > 0 ? Plus : Minus;
  const latest = useRef({ value, update });
  latest.current = { value, update };
  const timer = useRef<number | undefined>(undefined);
  const repeated = useRef(false);
  function stop() {
    window.clearTimeout(timer.current);
  }
  useEffect(() => {
    window.addEventListener('blur', stop);
    return () => {
      stop();
      window.removeEventListener('blur', stop);
    };
  }, []);
  useEffect(() => {
    if (disabled) stop();
  }, [disabled]);

  return (
    <button
      type="button"
      aria-label={label}
      disabled={disabled}
      onPointerDown={(event) => {
        if (!event.isPrimary || event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        repeated.current = false;
        // Count ticks from the start of the hold even when React batches renders.
        let next: number | undefined;
        let delay = 160;
        function repeat() {
          repeated.current = true;
          next = (next ?? latest.current.value) + delta;
          latest.current.update(next);
          timer.current = window.setTimeout(repeat, delay);
          delay = Math.max(55, delay - 15);
        }
        timer.current = window.setTimeout(repeat, 400);
      }}
      onPointerUp={stop}
      onPointerCancel={stop}
      onLostPointerCapture={stop}
      onContextMenu={(event) => event.preventDefault()}
      onClick={(event) => {
        // A long press ends with a click. Keyboard activation still steps once.
        if (!repeated.current || event.detail === 0) update(value + delta);
      }}
    >
      <Icon size={16} />
    </button>
  );
}

type TempoStepperProps = { value: number } & (
  | { bpm?: false; change: (value: number) => void }
  | { bpm: true; linked: boolean; change: (value: number | null) => void }
);

interface Drag {
  id: number;
  x: number;
  y: number;
  start: number;
  linked: boolean;
  moved: boolean;
}

/** Edit a practice tempo by typing, dragging sideways or holding a step button. */
export function TempoStepper(props: TempoStepperProps) {
  const { bpm, value, change } = props;
  const { t } = useI18n();
  const [draft, setDraft] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const [dragging, setDragging] = useState(false);
  const surface = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const drag = useRef<Drag | null>(null);
  usePreventStylusHandwriting(surface, !editing);
  const min = bpm ? Math.min(20, value) : 25;
  const max = bpm ? Math.max(300, value) : 200;
  const step = bpm ? 1 : 5;
  const label = t(bpm ? 'tempoBpm' : 'tempoPercent');

  function update(n: number) {
    const next = Math.max(min, Math.min(max, n));
    if (next !== value) change(next);
  }

  function scrub(gesture: Drag, x: number) {
    const dx = x - gesture.x;
    if (!gesture.moved && Math.abs(dx) < 5) return;
    gesture.moved = true;
    const distance = Math.max(0, Math.abs(dx) - 4);
    const next = gesture.start + Math.sign(dx) * Math.round(distance / 2);
    // Snap to original speed only when approaching it.
    const nearOriginal = Math.abs(next - 100) <= 2;
    const approaching = Math.abs(next - 100) < Math.abs(gesture.start - 100);
    update(!bpm && nearOriginal && approaching ? 100 : next);
  }

  function cancelDrag() {
    const gesture = drag.current;
    drag.current = null;
    if (!gesture?.moved) return;
    setDragging(false);
    if (props.bpm && gesture.linked) props.change(null);
    else change(gesture.start);
  }

  return (
    <div className="tempo-stepper">
      <strong>{t(bpm ? 'metronome' : 'tempoTitle')}</strong>
      <div className="tempo-adjust">
        <StepButton
          delta={-step}
          value={value}
          label={label + ' · ' + t('tempoDown')}
          disabled={value <= min}
          update={update}
        />
        <TooltipHint label={t('tempoAdjust')} suppressed={dragging || editing}>
          <div
            ref={surface}
            className="tempo-value"
            data-dragging={dragging}
            onPointerDown={(event) => {
              if (editing || !event.isPrimary || event.button !== 0 || drag.current) return;
              // Defer focus until release so scrubbing never opens the touch keyboard.
              event.preventDefault();
              if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();
              event.currentTarget.setPointerCapture(event.pointerId);
              drag.current = {
                id: event.pointerId,
                x: event.clientX,
                y: event.clientY,
                start: value,
                linked: props.bpm ? props.linked : false,
                moved: false,
              };
            }}
            onPointerMove={(event) => {
              const gesture = drag.current;
              if (!gesture || gesture.id !== event.pointerId) return;
              scrub(gesture, event.clientX);
              if (gesture.moved) setDragging(true);
            }}
            onPointerUp={(event) => {
              const gesture = drag.current;
              if (!gesture || gesture.id !== event.pointerId) return;
              drag.current = null;
              setDragging(false);
              // A quick pen stroke can end without an intervening pointermove.
              scrub(gesture, event.clientX);
              if (!gesture.moved && Math.abs(event.clientY - gesture.y) < 5) {
                // Make the field writable before requesting the touch keyboard.
                flushSync(() => setEditing(true));
                input.current?.focus();
              }
            }}
            onLostPointerCapture={cancelDrag}
            onPointerCancel={cancelDrag}
          >
            <input
              ref={input}
              readOnly={!editing}
              inputMode="numeric"
              aria-label={label}
              aria-description={t('tempoAdjust')}
              value={draft ?? value}
              onFocus={(e) => {
                if (drag.current) {
                  e.currentTarget.blur();
                  return;
                }
                setEditing(true);
                e.currentTarget.select();
              }}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Escape') e.currentTarget.value = String(value);
                if (e.key === 'Enter' || e.key === 'Escape') e.currentTarget.blur();
                if (['ArrowLeft', 'ArrowDown', 'ArrowRight', 'ArrowUp'].includes(e.key)) {
                  e.preventDefault();
                  const n = /^\d+$/.test(e.currentTarget.value)
                    ? Number(e.currentTarget.value)
                    : value;
                  setDraft(null);
                  update(n + (e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -1 : 1));
                }
              }}
              onBlur={(e) => {
                setEditing(false);
                if (/^\d+$/.test(e.currentTarget.value)) update(Number(e.currentTarget.value));
                setDraft(null);
              }}
            />
            <span>{bpm ? 'BPM' : '%'}</span>
            {dragging && <i style={{ width: ((value - min) / (max - min)) * 100 + '%' }} />}
          </div>
        </TooltipHint>
        <StepButton
          delta={step}
          value={value}
          label={label + ' · ' + t('tempoUp')}
          disabled={value >= max}
          update={update}
        />
      </div>
    </div>
  );
}
