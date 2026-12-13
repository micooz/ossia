import { sampleOverrides } from '../../generated/protocol.ts';
import type {
  PlaybackNoteGroup,
  SampleInstrument,
  ScorePlayback,
  ScoreSettings,
} from '../../generated/protocol.ts';
import { auditionSounds, SIMULTANEOUS_ONSET_SECONDS } from './playbackTimeline.ts';

function auditionDuration(group: PlaybackNoteGroup) {
  return Math.min(0.9, Math.max(0.18, group.durationSeconds ?? 0.6));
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
