import type { ReactNode } from 'react';

import { TooltipHint, TooltipProvider } from './ui/tooltip.tsx';

import './segmented.css';

export function Segmented({
  ariaLabel,
  value,
  options,
  disabled = false,
  onChange,
  compact = false,
}: {
  ariaLabel: string;
  value: string;
  options: {
    value: string;
    label: ReactNode;
    ariaLabel?: string;
    title?: string;
  }[];
  disabled?: boolean;
  onChange: (value: string) => void;
  compact?: boolean;
}) {
  return (
    <div className={`segmented${compact ? ' is-compact' : ''}`} role="group" aria-label={ariaLabel}>
      <TooltipProvider delayDuration={150}>
        {options.map((option) => {
          const button = (
            <button
              key={option.value}
              className="segment-button"
              type="button"
              aria-label={option.ariaLabel}
              aria-pressed={value === option.value}
              disabled={disabled}
              onClick={() => onChange(option.value)}
            >
              {option.label}
            </button>
          );
          return option.title ? (
            <TooltipHint key={option.value} label={option.title}>
              {button}
            </TooltipHint>
          ) : (
            button
          );
        })}
      </TooltipProvider>
    </div>
  );
}
