import { legatoSeconds, sampleOverrides } from '../generated/protocol.ts';
import type {
  PlaybackNote,
  PlaybackNoteGroup,
  SampleInstrument,
  ScorePlayback,
  ScoreSettings,
} from '../generated/protocol.ts';
import { auditionSounds, SIMULTANEOUS_ONSET_SECONDS } from './playbackTimeline.ts';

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

/** A missing gain in older scores still enables piano room sound. */
export function scorePerformance(note: PlaybackNote, instrument: SampleInstrument) {
  if (instrument === 'piano') return { gain: note.pianoBalanceGain ?? 1 };
  if (legatoSeconds[instrument] && note.expression && !note.ornamentAnchor)
    return { gain: 1, endGain: note.expression.endGain };
}

/** Resolve pedal tails and slur overlap against the selected bank. */
export function soundingDuration(note: PlaybackNote, instrument: SampleInstrument) {
  if (instrument === 'piano') return note.durationSeconds + (note.pianoSustainSeconds ?? 0);
  return (
    note.durationSeconds +
    (note.expression?.legato && !note.ornamentAnchor ? legatoSeconds[instrument] : 0)
  );
}

function auditionNote(timeline: ScorePlayback, member: PlaybackNoteGroup, pitch: number) {
  const { startSeconds: start, durationSeconds: duration } = member;
  if (start === null) return;
  let first: PlaybackNote | undefined;
  for (const note of timeline.notes) {
    if (note.partId !== member.partId) continue;
    if (note.ornamentAnchor) {
      if (
        member.elementIds.includes(note.ornamentAnchor) &&
        note.startSeconds >= start - SIMULTANEOUS_ONSET_SECONDS &&
        note.startSeconds <= start + (duration ?? 0) + SIMULTANEOUS_ONSET_SECONDS
      )
        return note;
      continue;
    }
    if (note.pitch !== pitch || Math.abs(note.startSeconds - start) > SIMULTANEOUS_ONSET_SECONDS)
      continue;
    // Same-part unisons can have different releases and velocities.
    if (
      duration === null ||
      Math.abs(note.durationSeconds - duration) <= SIMULTANEOUS_ONSET_SECONDS
    )
      return note;
    // Sustain can extend the performed duration beyond the written release.
    first ??= note;
  }
  return first;
}

/** Match each printed note to its own attack, including velocity and sound identity. */
export function auditionAttacks(
  timeline: ScorePlayback | null,
  members: PlaybackNoteGroup[],
  settings: ScoreSettings | null,
) {
  return auditionSounds(members).flatMap((member) =>
    member.pitches.map((pitch) => {
      const note = timeline ? auditionNote(timeline, member, pitch) : undefined;
      const instrument =
        note?.instrument ??
        timeline?.parts.find((part) => part.id === member.partId)?.instrument ??
        'piano';
      return {
        pitch,
        note,
        duration: note?.durationSeconds ?? member.durationSeconds ?? 0.6,
        instrument: playbackInstrument(instrument, member.partId, settings),
      };
    }),
  );
}
