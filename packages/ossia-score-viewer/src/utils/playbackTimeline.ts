import type { PlaybackNoteGroup, ScorePlayback } from '../generated/protocol.ts';

/** Maximum difference between attacks treated as simultaneous. */
export const SIMULTANEOUS_ONSET_SECONDS = 0.001;

export function measureSpanAt(timeline: ScorePlayback, position: number) {
  if (!timeline.systems.length) return null;
  const first = timeline.systems[0]!;
  return (
    timeline.systems.find(
      (candidate) => position >= candidate.startSeconds && position < candidate.endSeconds,
    ) ??
    (position < first.startSeconds ? first : timeline.systems.at(-1)) ??
    null
  );
}

/** Prefer the current pass when a printed target occurs more than once. */
export function playbackVisit<T extends { startSeconds: number | null }>(
  timeline: ScorePlayback,
  candidates: T[],
  position: number,
) {
  if (candidates.length < 2 || position <= 0 || position >= timeline.durationSeconds)
    return candidates[0];
  const active = measureSpanAt(timeline, position)?.repeatPasses;
  if (!active?.length) return candidates[0];

  // Candidates are in performance order. Preserve shared enclosing passes,
  // then take the first visit of any section newly entered by the jump.
  let best = candidates[0];
  let matched = 0;
  for (const candidate of candidates) {
    if (candidate.startSeconds === null) continue;
    const passes = measureSpanAt(timeline, candidate.startSeconds)?.repeatPasses;
    if (!passes) continue;
    let depth = 0;
    for (const pass of passes) {
      const current = active[depth];
      if (current?.startMeasure !== pass.startMeasure || current.pass !== pass.pass) break;
      depth++;
    }
    if (depth > matched) {
      best = candidate;
      matched = depth;
      if (depth === active.length) break;
    }
  }
  return best;
}

/** Time at which the playhead visits a printed notehead or rest. */
export function playheadOnset(group: PlaybackNoteGroup) {
  return group.playheadSeconds ?? group.startSeconds;
}

// A render is immutable. Grace notes can make playhead order differ from MIDI order.
const playheadIndexes = new WeakMap<
  ScorePlayback,
  { group: PlaybackNoteGroup; time: number; order: number }[]
>();

function playheadWindow(timeline: ScorePlayback, position: number, mode: 'latest' | 'exact') {
  let entries = playheadIndexes.get(timeline);
  if (!entries) {
    entries = [];
    for (const [order, group] of timeline.groups.entries()) {
      const time = playheadOnset(group);
      if (time !== null) entries.push({ group, time, order });
    }
    entries.sort((a, b) => a.time - b.time);
    playheadIndexes.set(timeline, entries);
  }
  let end = 0;
  let high = entries.length;
  while (end < high) {
    const mid = Math.floor((end + high) / 2);
    const time = entries[mid]!.time;
    const inRange =
      mode === 'latest'
        ? time <= position + SIMULTANEOUS_ONSET_SECONDS
        : time - position <= SIMULTANEOUS_ONSET_SECONDS;
    if (inRange) end = mid + 1;
    else high = mid;
  }
  if (!end) return [];
  const onset = mode === 'latest' ? entries[end - 1]!.time : position;
  let start = end;
  while (start && onset - entries[start - 1]!.time <= SIMULTANEOUS_ONSET_SECONDS) {
    start--;
  }
  return entries.slice(start, end).sort((a, b) => a.order - b.order);
}

/** Find the last visited printed column, including after a seek or repeat. */
export function playheadColumnAt(
  timeline: ScorePlayback,
  position: number,
  loop?: { start: number; end: number } | null,
) {
  const columns = timeline.columns;
  if (!columns?.length) return null;
  let low = 0;
  let high = columns.length;
  while (low < high) {
    const mid = Math.floor((low + high) / 2);
    const time = columns[mid]!.startSeconds;
    if (time <= position + SIMULTANEOUS_ONSET_SECONDS && (!loop || time < loop.end)) low = mid + 1;
    else high = mid;
  }
  const column = columns[low - 1];
  return column && (!loop || column.startSeconds >= loop.start) ? column : null;
}

/** Prefer a sounding group at the latest printed onset, falling back to a rest. */
export function groupAt(timeline: ScorePlayback, position: number) {
  const current = playheadWindow(timeline, position, 'latest');
  // A full-bar rest is centered. Follow the shortest simultaneous rest
  // so the next subdivision cannot pull the playhead back to the left.
  let rest: PlaybackNoteGroup | null = null;
  for (const { group } of current) {
    if (group.pitches.length) return group;
    if (!rest || (group.durationSeconds ?? Infinity) < (rest.durationSeconds ?? Infinity)) {
      rest = group;
    }
  }
  return rest;
}

/** Sounding groups across all parts at the specified printed onset. */
export function simultaneousGroups(timeline: ScorePlayback, onset: number) {
  return playheadWindow(timeline, onset, 'exact').flatMap(({ group }) =>
    group.pitches.length ? [group] : [],
  );
}

export function sameNoteGroup(left: PlaybackNoteGroup, right: PlaybackNoteGroup) {
  return (
    left.startSeconds === right.startSeconds &&
    left.elementIds.length === right.elementIds.length &&
    left.elementIds.every((elementId, index) => elementId === right.elementIds[index])
  );
}

export function sameVoice(left: PlaybackNoteGroup, right: PlaybackNoteGroup) {
  return left.staffIndex === right.staffIndex && left.voice === right.voice;
}

/** Select the next audition group using the same voice and optional onset stepping. */
export function adjacentAuditionGroup(
  timeline: ScorePlayback,
  anchor: PlaybackNoteGroup | null,
  direction: 'previous' | 'next',
  simultaneous: boolean,
) {
  if (!anchor) return timeline.groups[0];
  const groups = timeline.groups.filter((group) => sameVoice(group, anchor));
  const current = groups.findIndex((group) => sameNoteGroup(group, anchor));
  if (current < 0) return timeline.groups[0];
  const steps = simultaneous
    ? groups.filter(
        (group, index) =>
          group.startSeconds !== null &&
          !groups.slice(0, index).some((candidate) => sameOnset(candidate, group)),
      )
    : groups;
  const position = simultaneous ? steps.findIndex((group) => sameOnset(group, anchor)) : current;
  return steps[position + (direction === 'next' ? 1 : -1)];
}

export function sameOnset(left: PlaybackNoteGroup, right: PlaybackNoteGroup) {
  return (
    left.startSeconds !== null &&
    right.startSeconds !== null &&
    Math.abs(left.startSeconds - right.startSeconds) <= SIMULTANEOUS_ONSET_SECONDS
  );
}

export function auditionMembers(
  timeline: ScorePlayback | null,
  group: PlaybackNoteGroup,
  simultaneous: boolean,
) {
  if (!simultaneous || group.startSeconds === null || !group.pitches.length) return [group];
  return (
    timeline?.groups.filter(
      (candidate) => candidate.pitches.length > 0 && sameOnset(candidate, group),
    ) ?? [group]
  );
}

export function combinedAuditionGroup(members: PlaybackNoteGroup[], primary: PlaybackNoteGroup) {
  if (members.length === 1) return primary;
  return {
    elementIds: [...new Set(members.flatMap((member) => member.elementIds))],
    pitches: [...new Set(members.flatMap((member) => member.pitches))].sort((a, b) => a - b),
    staffIndex: primary.staffIndex,
    voice: primary.voice,
    startSeconds: primary.startSeconds,
    durationSeconds: Math.max(...members.map((member) => member.durationSeconds ?? 0)) || null,
    partId: primary.partId,
  };
}

/** Play one attack for duplicate notation of the same MIDI performer. */
export function auditionSounds(members: PlaybackNoteGroup[]) {
  const seen = new Set<string>();
  return members.flatMap((member) => {
    const pitches = member.pitches.filter((pitch) => {
      if (!member.partId) return true;
      const key = JSON.stringify([
        member.partId,
        pitch,
        member.startSeconds,
        member.durationSeconds,
      ]);
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    });
    return pitches.length ? [{ ...member, pitches }] : [];
  });
}
