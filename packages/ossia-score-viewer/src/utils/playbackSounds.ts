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

/** Score-only seating and open piano strings, aligned with audio/stage.rs. */
export interface Stage {
  pan?: number;
  players?: number;
  string?: { hz: number; time: number };
}

/** Use the selected banks and only the performers in the audible timeline. */
export function scoreMix(notes: readonly PlaybackNote[], settings: ScoreSettings | null) {
  const banks = notes.map((n) => playbackInstrument(n.instrument, n.partId, settings));
  const seats = notes.map((n, i) => {
    const key = banks[i]!;
    if (key === 'drums') return;
    const section = ['violin', 'viola', 'guitar', 'harp'].includes(key)
      ? 0
      : ['cello', 'contrabass', 'bassoon', 'tuba'].includes(key)
        ? 2
        : 1;
    return section + '/' + key + '/' + n.partId;
  });
  const players = [...new Set(seats.filter((s) => s !== undefined))].sort();
  const positions = new Map(
    players.map((key, i) => [key, 0.22 * ((2 * i) / Math.max(1, players.length - 1) - 1)]),
  );
  const result = new Map<PlaybackNote, Stage>();
  const held = new Map<string, Map<number, number>>();
  let first = 0;
  while (first < notes.length) {
    let next = first;
    const start = notes[first]!.startSeconds;
    do {
      const note = notes[next]!;
      const seat = seats[next];
      const stage: Stage = {};
      if (seat && players.length > 1) {
        stage.pan = positions.get(seat);
        stage.players = players.length;
      }
      if (banks[next] === 'piano') {
        const keys = held.get(note.partId);
        if (keys)
          for (const [offset, partial] of [
            [12, 1],
            [19, 1],
            [24, 1],
            [-12, 2],
            [7, 2],
            [-7, 3],
          ] as const) {
            const end = keys.get(note.pitch - offset);
            if (end === undefined) continue;
            const time = end - start - (note.pianoDelaySeconds ?? 0);
            const hz = 440 * 2 ** ((note.pitch - 69) / 12) * partial;
            if (time >= 0.08 && hz >= 80 && hz <= 2000) {
              stage.string = { hz, time };
              break;
            }
          }
      }
      if (stage.players || stage.string) result.set(note, stage);
      next++;
    } while (next < notes.length && notes[next]!.startSeconds === start);
    // Keep simultaneous attacks independent of MIDI event order.
    for (; first < next; first++) {
      if (banks[first] !== 'piano') continue;
      const n = notes[first]!;
      const keys = held.get(n.partId) ?? new Map<number, number>();
      keys.set(n.pitch, Math.max(keys.get(n.pitch) ?? 0, start + soundingDuration(n, 'piano')));
      held.set(n.partId, keys);
    }
  }
  return result;
}

/** A missing gain in older scores still enables piano room sound. */
export function scorePerformance(
  note: PlaybackNote,
  instrument: SampleInstrument,
  stage?: Stage,
  rate = 1,
) {
  if (instrument === 'piano') {
    const result = { gain: note.pianoBalanceGain ?? 1, ...stage };
    // The soundboard decay uses wall time. A supporting key may close sooner.
    if (stage?.string)
      result.string = { hz: stage.string.hz, time: Math.min(0.32, stage.string.time / rate) };
    return result;
  }
  if (legatoSeconds[instrument] && note.expression && !note.ornamentAnchor)
    return { gain: 1, endGain: note.expression.endGain, ...stage };
  if (stage) return { gain: 1, ...stage };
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
