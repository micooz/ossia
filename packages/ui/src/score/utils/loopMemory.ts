import type { ScorePlayback } from '../../generated/protocol.ts';
import { loopStaves } from './loopStaff.ts';
import { measureLoop, type PlaybackLoop } from './playbackLoop.ts';

const key = (viewKey: string) => 'ossia:loop:v1:' + viewKey;

/** Rebind both endpoints to the current timeline, including repeated measures. */
export function readLoop(viewKey: string, timeline: ScorePlayback) {
  try {
    const data: unknown = JSON.parse(localStorage.getItem(key(viewKey)) ?? 'null');
    if (
      !data ||
      typeof data !== 'object' ||
      !('sourceHash' in data) ||
      data.sourceHash !== timeline.sourceHash ||
      !('active' in data) ||
      typeof data.active !== 'boolean' ||
      !('first' in data) ||
      !('last' in data)
    )
      return null;
    function resolve(value: unknown) {
      if (!Array.isArray(value)) return;
      const [index, start, end] = value;
      if (!Number.isSafeInteger(index)) return;
      const span = timeline.systems[index];
      if (
        span &&
        span.measureStart === start &&
        span.measureEnd === end &&
        span.endSeconds > span.startSeconds
      )
        return span;
    }
    const first = resolve(data.first);
    const last = resolve(data.last);
    if (!first || !last || last.startSeconds < first.startSeconds) return null;
    // A saved single staff has no separate bottom endpoint.
    const top = 'staffIndex' in data ? data.staffIndex : null;
    const bottom = 'staffEnd' in data ? data.staffEnd : top;
    if (top === null && bottom === null)
      return { active: data.active, range: measureLoop(first, last) };
    const staves = loopStaves(timeline);
    if (
      typeof top !== 'number' ||
      typeof bottom !== 'number' ||
      top > bottom ||
      !staves.has(top) ||
      !staves.has(bottom)
    )
      return null;
    return { active: data.active, range: measureLoop(first, last, { top, bottom }) };
  } catch {
    return null;
  }
}

/** Persist confirmed measures, never temporary drag positions, geometry or playback time. */
export function rememberLoop(
  viewKey: string,
  timeline: ScorePlayback,
  range: PlaybackLoop,
  active: boolean,
) {
  function endpoint(span: PlaybackLoop['first']) {
    return [timeline.systems.indexOf(span), span.measureStart, span.measureEnd];
  }
  try {
    localStorage.setItem(
      key(viewKey),
      JSON.stringify({
        sourceHash: timeline.sourceHash,
        active,
        staffIndex: range.staffRange?.top ?? null,
        staffEnd: range.staffRange?.bottom ?? null,
        first: endpoint(range.first),
        last: endpoint(range.last),
      }),
    );
  } catch {
    // Practice remains available when browser storage is disabled.
  }
}
