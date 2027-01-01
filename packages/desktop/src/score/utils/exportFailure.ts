import { describe } from '@ossia/viewer/errors.ts';

import type { useI18n } from '../../i18n.tsx';
import { ApiError } from './api.ts';

type I18n = ReturnType<typeof useI18n>;
type Failure = {
  title: string;
  message: string;
  advice?: string;
  details?: {
    summary: string;
    caption: string;
    rows: { label: string; value: string }[];
  };
};

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function measure(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value > 0;
}

const units = {
  4: ['quarterDurationOne', 'quarterDuration', 'quarterFraction'],
  8: ['eighthDurationOne', 'eighthDuration', 'eighthFraction'],
  16: ['sixteenthDurationOne', 'sixteenthDuration', 'sixteenthFraction'],
} as const;

// Keep the backend's reduced fractions exact, including values below one unit.
function duration(value: unknown, unit: keyof typeof units, { t, language }: I18n) {
  if (typeof value !== 'string' || !/^\d+(?:\/[1-9]\d*)?$/.test(value)) return;
  const [n, d = '1'] = value.split('/');
  const [one, other, fraction] = units[unit];
  if (d !== '1') return t(Number(n) < Number(d) ? fraction : other, { value });
  return t(new Intl.PluralRules(language).select(Number(n)) === 'one' ? one : other, { value });
}

function staffTiming(detail: Record<string, unknown>, i18n: I18n): Failure | undefined {
  const issue = detail.alignment;
  if (!record(issue)) return;
  const { start, end, repeatEnd, repeatStart, staves, unit } = issue;
  const boundary = repeatStart ?? repeatEnd;
  if (
    !measure(start) ||
    !measure(end) ||
    start > end ||
    !measure(boundary) ||
    (repeatStart !== undefined && repeatEnd !== null) ||
    (unit !== 4 && unit !== 8 && unit !== 16) ||
    !Array.isArray(staves) ||
    staves.length < 2
  )
    return;
  const { t } = i18n;
  const difference = duration(issue.difference, unit, i18n);
  if (!difference) return;
  const rows = [];
  for (const row of staves) {
    if (!record(row) || typeof row.staff !== 'string') return;
    const value = duration(row.value, unit, i18n);
    if (!value) return;
    rows.push({ label: t('staffDuration', { staff: row.staff }), value });
  }
  const range = t(start === end ? 'measure' : 'measureInterval', { start, end });
  return {
    title: t('repeatMismatch'),
    message: t(repeatStart === undefined ? 'timingAtMeasure' : 'timingAtRepeatStart', {
      measure: t('measure', { start: boundary }),
      duration: difference,
    }),
    advice: t('checkStaffTiming', { range }),
    details: {
      summary: t('compareStaffTiming'),
      caption: issue.totals === true ? t('rangeDuration', { range }) : t('perMeasure'),
      rows,
    },
  };
}

/** Localize recognized diagnostics and keep the original reason for other failures. */
export function describeExportFailure(error: unknown, i18n: I18n): Failure {
  if (error instanceof ApiError && record(error.detail)) {
    const timing = staffTiming(error.detail, i18n);
    if (timing) return timing;
  }
  return { title: i18n.t('exportFailed'), message: describe(error) };
}
