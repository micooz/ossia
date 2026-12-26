import { useEffect, useMemo, useRef, useState } from 'react';

import type { ScorePlayback } from '../generated/protocol.ts';
import type { ScoreMemoryStore } from '../scoreMemory.ts';
import { encodeLoop, readLoop, rememberLoop } from '../utils/loopMemory.ts';
import { loopStaves } from '../utils/loopStaff.ts';
import { loopBetween, type LoopPoint, type PlaybackLoop } from '../utils/playbackLoop.ts';
import { focusScorePage } from '../utils/scoreFocus.ts';

function sameLoop(a: PlaybackLoop | null, b: PlaybackLoop | null) {
  return (
    a?.first === b?.first &&
    a?.last === b?.last &&
    a?.staffRange?.top === b?.staffRange?.top &&
    a?.staffRange?.bottom === b?.staffRange?.bottom
  );
}

/** Keep unconfirmed range gestures separate from the sounding loop. */
export function usePlaybackLoop(
  timeline: ScorePlayback | null,
  viewKey: string,
  enabled: boolean,
  apply: (range: PlaybackLoop | null) => void,
  store?: ScoreMemoryStore,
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
  const source = useRef<{ timeline: ScorePlayback | null; viewKey: string } | null>(null);
  useEffect(() => {
    const sameSource = source.current?.timeline === timeline && source.current.viewKey === viewKey;
    source.current = { timeline, viewKey };
    const memory = timeline ? readLoop(viewKey, timeline, store) : null;
    const next = memory?.range ?? null;
    const nextRange = memory?.active ? next : null;
    // A new store may only change tempo or the viewport. Leave playback and gestures alone.
    if (sameSource && sameLoop(saved, next) && sameLoop(range, nextRange)) return;
    setActive(memory?.active ?? false);
    setSaved(next);
    if (timeline && (sameSource ? !sameLoop(range, nextRange) : nextRange !== null))
      apply(nextRange);
    setAnchor(null);
    setPreview(null);
  }, [timeline, viewKey, store]);
  function cancel() {
    setAnchor(null);
    setPreview(null);
  }
  function commit(first: LoopPoint, last: LoopPoint) {
    const next = loopBetween(first, last, staves);
    cancel();
    setSaved(next);
    if (timeline) rememberLoop(viewKey, timeline, next, true, store);
    apply(next);
    focusScorePage();
  }
  function toggle() {
    if (!enabled) return;
    cancel();
    if (saved) {
      if (timeline) rememberLoop(viewKey, timeline, saved, !active, store);
      apply(active ? null : saved);
    }
    setActive(!active);
    focusScorePage();
  }
  return {
    snapshot: () => (timeline && saved ? encodeLoop(timeline, saved, active) : null),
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
