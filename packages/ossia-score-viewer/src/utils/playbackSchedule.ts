import type {
  PlaybackNote,
  SampleInstrument,
  ScorePlayback,
  ScoreSettings,
} from '../generated/protocol.ts';
import { playbackInstrument, soundingDuration } from './playbackSounds.ts';

/** Pick the next contiguous run of notes inside the scheduler horizon. */
export function scheduleWindow(
  notes: readonly PlaybackNote[],
  index: number,
  position: number,
  horizon: number,
  change?: { position: number; settings: ScoreSettings | null; strict: boolean },
) {
  if (change) {
    // retime() cancels every future source. A chord can straddle that
    // instant, with pending keys interleaved with keys already sounding.
    // Leave room for the full 35 ms of piano phrasing and chord spread.
    const floor = change.position - (change.strict ? 0 : 0.05);
    while (index > 0 && notes[index - 1]!.startSeconds > floor) index--;
    let end = index;
    while (end < notes.length && notes[end]!.startSeconds <= horizon) end++;
    const pending = notes.slice(index, end).filter((note) => {
      const instrument = playbackInstrument(note.instrument, note.partId, change.settings);
      return attackTiming(note, instrument, change.strict).start > change.position;
    });
    return { notes: pending, nextIndex: end };
  }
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

/** Keep the release fixed, even when seeking into a staggered chord. */
export function attackTiming(
  note: PlaybackNote,
  instrument: SampleInstrument,
  strict: boolean,
  elapsed = 0,
) {
  const delay = !strict && instrument === 'piano' ? (note.pianoDelaySeconds ?? 0) : 0;
  return {
    start: note.startSeconds + Math.max(elapsed, delay),
    duration: soundingDuration(note, instrument) - Math.max(elapsed, delay),
    offset: Math.max(0, elapsed - delay),
  };
}
