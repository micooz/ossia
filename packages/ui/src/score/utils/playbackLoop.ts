import type { PlaybackNote, PlaybackSystemSpan } from '../../generated/protocol.ts';

/** Inclusive staff indices, independent of the order of the two measures. */
export interface StaffRange {
  top: number;
  bottom: number;
}

export function includesStaff(range: StaffRange, index: number | null) {
  return index !== null && index >= range.top && index <= range.bottom;
}

/** A pair of printed measures in performance order, with an exclusive end time. */
export interface PlaybackLoop {
  staffRange: StaffRange | null;
  first: PlaybackSystemSpan;
  last: PlaybackSystemSpan;
  start: number;
  end: number;
}

export function measureLoop(
  a: PlaybackSystemSpan,
  b: PlaybackSystemSpan,
  staffRange: StaffRange | null = null,
): PlaybackLoop {
  const [first, last] = a.startSeconds <= b.startSeconds ? [a, b] : [b, a];
  return { staffRange, first, last, start: first.startSeconds, end: last.endSeconds };
}

export interface LoopPoint {
  span: PlaybackSystemSpan;
  staffIndex: number | null;
}

/** Select a rectangle in measure and staff order, even across systems. */
export function loopBetween(a: LoopPoint, b: LoopPoint, staves?: ReadonlySet<number>) {
  if (a.staffIndex === null || b.staffIndex === null) return measureLoop(a.span, b.span);
  const range = {
    top: Math.min(a.staffIndex, b.staffIndex),
    bottom: Math.max(a.staffIndex, b.staffIndex),
  };
  const all = staves && [...staves].every((index) => includesStaff(range, index));
  return measureLoop(a.span, b.span, all ? null : range);
}

/** Correct division rounding at the same absolute boundaries used to schedule attacks. */
export function loopCycle(time: number, loop: PlaybackLoop) {
  const length = loop.end - loop.start;
  const cycle = Math.max(0, Math.floor((time - loop.start) / length));
  if (time >= loop.start + (cycle + 1) * length) return cycle + 1;
  if (cycle > 0 && time < loop.start + cycle * length) return cycle - 1;
  return cycle;
}

/** The audio clock stays linear. Only the score position wraps. */
export function loopPosition(time: number, loop?: PlaybackLoop | null) {
  if (!loop || time < loop.end) return time;
  const length = loop.end - loop.start;
  const boundary = loop.start + loopCycle(time, loop) * length;
  return loop.start + (time - boundary);
}

/** Include notes held across the left edge once per pass, at their sample offset. */
export function loopAttacks(notes: PlaybackNote[], loop: PlaybackLoop) {
  return notes
    .filter(
      (note) =>
        note.startSeconds < loop.end && note.startSeconds + note.durationSeconds > loop.start,
    )
    .map((note) => ({
      note,
      startSeconds: Math.max(note.startSeconds, loop.start),
      offset: Math.max(0, loop.start - note.startSeconds),
    }));
}

/** Emit each onset in [from, until) on the unwrapped clock, even for multi-pass windows. */
export function loopWindow<T extends { startSeconds: number }>(
  events: readonly T[],
  loop: PlaybackLoop,
  from: number,
  until: number,
) {
  const result: { event: T; time: number; end: number }[] = [];
  const length = loop.end - loop.start;
  if (!events.length || length <= 0 || until <= from) return result;
  for (let cycle = loopCycle(from, loop); loop.start + cycle * length < until; cycle++) {
    const shift = cycle * length;
    let low = 0,
      high = events.length;
    while (low < high) {
      const mid = (low + high) >>> 1;
      if (events[mid]!.startSeconds + shift < from) low = mid + 1;
      else high = mid;
    }
    for (let i = low; i < events.length; i++) {
      const event = events[i]!;
      const time = event.startSeconds + shift;
      if (time >= until || event.startSeconds >= loop.end) break;
      if (event.startSeconds >= loop.start) result.push({ event, time, end: loop.end + shift });
    }
  }
  return result;
}
