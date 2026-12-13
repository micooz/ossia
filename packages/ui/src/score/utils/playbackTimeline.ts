import { sampleOverrides } from '../../generated/protocol.ts';
import type {
  PlaybackNoteGroup,
  SampleInstrument,
  ScorePlayback,
  ScoreSettings,
} from '../../generated/protocol.ts';

const SIMULTANEOUS_ONSET_SECONDS = 0.001;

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

/** Prefer a sounding group at the latest printed onset, falling back to a rest. */
export function groupAt(timeline: ScorePlayback, position: number) {
  const current = playheadWindow(timeline, position, 'latest');
  return current.find(({ group }) => group.pitches.length)?.group ?? current[0]?.group ?? null;
}

/** Sounding groups across all parts at the specified printed onset. */
export function simultaneousGroups(timeline: ScorePlayback, onset: number) {
  return playheadWindow(timeline, onset, 'exact').flatMap(({ group }) =>
    group.pitches.length ? [group] : [],
  );
}

export function sameNoteGroup(left: PlaybackNoteGroup, right: PlaybackNoteGroup) {
  return (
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

export function auditionDuration(group: PlaybackNoteGroup) {
  return Math.min(0.9, Math.max(0.18, group.durationSeconds ?? 0.6));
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

/** Sample choices that preserve the part’s key mapping. */
export function compatibleBanks(instrument: SampleInstrument): readonly SampleInstrument[] {
  return sampleOverrides[instrument];
}

/** An override must preserve the meaning of the keys, even after a part ID was reused. */
export function playbackInstrument(
  instrument: SampleInstrument,
  partId: string | null,
  settings: ScoreSettings | null,
) {
  const override = partId ? settings?.instruments[partId] : undefined;
  return override && compatibleBanks(instrument).includes(override) ? override : instrument;
}

/** Match each printed note to its own attack, including velocity and sound identity. */
export function auditionAttacks(
  timeline: ScorePlayback | null,
  members: PlaybackNoteGroup[],
  settings: ScoreSettings | null,
) {
  return auditionSounds(members).flatMap((member) =>
    member.pitches.map((pitch) => {
      const note = timeline?.notes.find((candidate) => {
        const start = member.startSeconds;
        if (candidate.partId !== member.partId || start === null) return false;
        if (candidate.ornamentAnchor) {
          return (
            member.elementIds.includes(candidate.ornamentAnchor) &&
            candidate.startSeconds >= start - 0.001 &&
            candidate.startSeconds <= start + (member.durationSeconds ?? 0) + 0.001
          );
        }
        return (
          candidate.pitch === pitch &&
          Math.abs(candidate.startSeconds - start) <= SIMULTANEOUS_ONSET_SECONDS
        );
      });
      const instrument =
        note?.instrument ??
        timeline?.parts.find((part) => part.id === member.partId)?.instrument ??
        'piano';
      return {
        pitch,
        note,
        duration: auditionDuration(member),
        instrument: playbackInstrument(instrument, member.partId, settings),
      };
    }),
  );
}
