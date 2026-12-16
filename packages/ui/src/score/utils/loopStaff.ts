import type { ScorePlayback } from '../../generated/protocol.ts';
import { includesStaff, type StaffRange } from './playbackLoop.ts';
import { SIMULTANEOUS_ONSET_SECONDS } from './playbackTimeline.ts';

/** Staves without a timed part cannot be isolated from the mix. */
export function loopStaves(timeline: ScorePlayback | null) {
  const staves = new Set<number>();
  for (const group of timeline?.groups ?? []) {
    if (
      group.partId &&
      group.staffIndex !== null &&
      group.pitches.length &&
      group.startSeconds !== null
    )
      staves.add(group.staffIndex);
  }
  return staves;
}

/** Keep the full meter and measure clock while isolating attacks on the selected staves. */
export function staffPlayback(timeline: ScorePlayback, range: StaffRange): ScorePlayback {
  const groups = timeline.groups.filter((group) => includesStaff(range, group.staffIndex));
  const parts = new Set(
    groups.flatMap((group) => (group.partId && group.pitches.length ? [group.partId] : [])),
  );
  const shared = new Set(
    timeline.groups.flatMap((group) =>
      !includesStaff(range, group.staffIndex) &&
      group.partId &&
      group.pitches.length &&
      parts.has(group.partId)
        ? [group.partId]
        : [],
    ),
  );
  // Both hands of a grand staff can share a MIDI performer. Match its printed attacks.
  const onsets = new Map<string, Map<number, number[]>>();
  const anchors = new Set<string>();
  for (const group of groups) {
    if (!group.partId || !shared.has(group.partId) || group.startSeconds === null) continue;
    for (const id of group.elementIds) anchors.add(id);
    const pitches = onsets.get(group.partId) ?? new Map<number, number[]>();
    onsets.set(group.partId, pitches);
    for (const pitch of group.pitches) {
      const times = pitches.get(pitch) ?? [];
      times.push(group.startSeconds);
      pitches.set(pitch, times);
    }
  }
  const notes = timeline.notes.filter((note) => {
    if (!parts.has(note.partId)) return false;
    if (!shared.has(note.partId)) return true;
    if (note.ornamentAnchor) return anchors.has(note.ornamentAnchor);
    return onsets
      .get(note.partId)
      ?.get(note.pitch)
      ?.some((time) => Math.abs(time - note.startSeconds) <= SIMULTANEOUS_ONSET_SECONDS);
  });
  return { ...timeline, notes, groups };
}
