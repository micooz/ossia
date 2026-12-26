import type { PlaybackNote, ScorePlayback, ScoreSettings } from '../generated/protocol.ts';
import { playbackInstrument, soundingDuration } from './playbackSounds.ts';

/** Pick the next contiguous run of notes inside the scheduler horizon. */
export function scheduleWindow(
  notes: readonly PlaybackNote[],
  index: number,
  position: number,
  horizon: number,
) {
  let next = index;
  while (next < notes.length && notes[next]!.startSeconds < position) next += 1;
  const start = next;
  while (next < notes.length && notes[next]!.startSeconds <= horizon) next += 1;
  return { notes: notes.slice(start, next), nextIndex: next };
}

/** Resolve only attacks in the upcoming window and notes still held at a seek. */
export function prepareWindow(
  timeline: ScorePlayback,
  settings: ScoreSettings | null,
  index: number,
  until: number,
  offset = 0,
) {
  const attacks = [];
  let firstOnset = index;
  while (index < timeline.notes.length && timeline.notes[index]!.startSeconds <= until) {
    const note = timeline.notes[index++]!;
    const instrument = playbackInstrument(note.instrument, note.partId, settings);
    const elapsed = offset - note.startSeconds;
    if (elapsed > 0.0001) {
      firstOnset = index;
      if (elapsed >= soundingDuration(note, instrument)) continue;
    }
    attacks.push({
      note,
      pitch: note.pitch,
      instrument,
      offset: elapsed > 0.0001 ? elapsed : 0,
    });
  }
  return { attacks, firstOnset, nextIndex: index };
}
