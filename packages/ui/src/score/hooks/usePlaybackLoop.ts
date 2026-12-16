import { useEffect, useMemo, useState } from 'react';

import type { ScorePlayback } from '../../generated/protocol.ts';
import { readLoop, rememberLoop } from '../utils/loopMemory.ts';
import { loopStaves } from '../utils/loopStaff.ts';
import { loopBetween, type LoopPoint, type PlaybackLoop } from '../utils/playbackLoop.ts';
import { focusScorePage } from '../utils/scoreFocus.ts';

/** Keep unconfirmed range gestures separate from the sounding loop. */
export function usePlaybackLoop(
  timeline: ScorePlayback | null,
  viewKey: string,
  enabled: boolean,
  apply: (range: PlaybackLoop | null) => void,
) {
  const staves = useMemo(() => loopStaves(timeline), [timeline]);
  const [active, setActive] = useState(false);
  const [saved, setSaved] = useState<PlaybackLoop | null>(null);
  const range = active ? saved : null;
  const staffName = useMemo(() => {
    if (!timeline || !range?.staffRange || range.staffRange.top !== range.staffRange.bottom) return;
    const index = range.staffRange.top;
    const ids = new Set(
      timeline.groups
        .filter((g) => g.staffIndex === index && g.pitches.length)
        .map((g) => g.partId),
    );
    const names = timeline.parts
      .filter((part) => ids.has(part.id) && part.name)
      .map((part) => part.name);
    return names.length === 1 ? names[0] : undefined;
  }, [timeline, range]);
  const [anchor, setAnchor] = useState<LoopPoint | null>(null);
  const [preview, setPreview] = useState<PlaybackLoop | null>(null);
  useEffect(() => {
    const memory = timeline ? readLoop(viewKey, timeline) : null;
    setActive(memory?.active ?? false);
    setSaved(memory?.range ?? null);
    if (memory?.active) apply(memory.range);
    setAnchor(null);
    setPreview(null);
  }, [timeline, viewKey]);
  function cancel() {
    setAnchor(null);
    setPreview(null);
  }
  function commit(first: LoopPoint, last: LoopPoint) {
    const next = loopBetween(first, last, staves);
    cancel();
    setSaved(next);
    if (timeline) rememberLoop(viewKey, timeline, next, true);
    apply(next);
    focusScorePage();
  }
  function toggle() {
    if (!enabled) return;
    cancel();
    if (saved) {
      if (timeline) rememberLoop(viewKey, timeline, saved, !active);
      apply(active ? null : saved);
    }
    setActive(!active);
    focusScorePage();
  }
  return {
    active,
    staves,
    staffName,
    range,
    anchor,
    preview,
    enabled,
    toggle,
    cancel,
    commit,
    setPreview,
    escape: () => {
      if (anchor || preview) cancel();
      else toggle();
    },
    choose(measure: LoopPoint) {
      if (anchor) commit(anchor, measure);
      else {
        setAnchor(measure);
        setPreview(loopBetween(measure, measure, staves));
        focusScorePage();
      }
    },
  };
}
export type LoopController = ReturnType<typeof usePlaybackLoop>;
