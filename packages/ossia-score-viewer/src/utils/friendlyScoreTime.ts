export type FriendlyScoreTime =
  | { kind: 'today'; time: string }
  | { kind: 'yesterday' }
  | { kind: 'day-before-yesterday' }
  | { kind: 'this-week' }
  | { kind: 'date'; date: string };

function localDayNumber(date: Date) {
  return Math.floor(
    Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / (24 * 60 * 60 * 1000),
  );
}

/** Format by local calendar day and a Monday-based week. */
export function friendlyScoreTime(value: string, now: Date, locale: string): FriendlyScoreTime {
  const date = new Date(value);
  const day = localDayNumber(date);
  const today = localDayNumber(now);
  const difference = today - day;
  if (difference === 0) {
    return {
      kind: 'today',
      time: new Intl.DateTimeFormat(locale, {
        hour: '2-digit',
        minute: '2-digit',
        hourCycle: 'h23',
      }).format(date),
    };
  }
  if (difference === 1) return { kind: 'yesterday' };
  if (difference === 2) return { kind: 'day-before-yesterday' };
  const mondayOffset = (now.getDay() + 6) % 7;
  const startOfWeek = today - mondayOffset;
  if (difference > 2 && day >= startOfWeek) return { kind: 'this-week' };
  return {
    kind: 'date',
    date: new Intl.DateTimeFormat(locale, { month: 'short', day: 'numeric' }).format(date),
  };
}
