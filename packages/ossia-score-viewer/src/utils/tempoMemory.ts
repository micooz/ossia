import type { ScoreMemoryStore } from '../scoreMemory.ts';
/** Practice preferences shared by the versions of a score. Null BPM follows playback. */
export interface TempoPreferences {
  rate: number;
  scoreVolume: number;
  volume: number;
  scoreVolumeBeforeMute?: number;
  volumeBeforeMute?: number;
  bpm: number | null;
  accents: number[];
  visual: boolean;
}

/** Practice levels used for new scores and muted scores without a previous level. */
export const defaultTempo: TempoPreferences = {
  rate: 1,
  scoreVolume: 100,
  volume: 100,
  bpm: null,
  accents: [0],
  visual: false,
};
const key = (documentId: string) => `ossia:tempo:v1:${documentId}`;

function readVolume(value: unknown) {
  return typeof value === 'number' && value >= 0 && value <= 100 ? value : undefined;
}

/** Keep transport state and score-derived meter out of persistent storage. */
export function readTempo(
  documentId: string | undefined,
  store?: ScoreMemoryStore,
): TempoPreferences {
  if (!documentId) return defaultTempo;
  try {
    const data: unknown = JSON.parse((store ?? localStorage).getItem(key(documentId)) ?? 'null');
    if (!data || typeof data !== 'object') return defaultTempo;
    const rate = 'rate' in data ? data.rate : null;
    const bpm = 'bpm' in data ? data.bpm : null;
    const accents = 'accents' in data ? data.accents : null;
    return {
      visual: 'visual' in data && data.visual === true,
      accents:
        Array.isArray(accents) && accents.every((n) => Number.isInteger(n) && n >= 0 && n < 255)
          ? accents
          : defaultTempo.accents,
      rate: typeof rate === 'number' && rate >= 0.25 && rate <= 2 ? rate : defaultTempo.rate,
      scoreVolume:
        readVolume('scoreVolume' in data && data.scoreVolume) ?? defaultTempo.scoreVolume,
      volume: readVolume('volume' in data && data.volume) ?? defaultTempo.volume,
      scoreVolumeBeforeMute:
        readVolume('scoreVolumeBeforeMute' in data && data.scoreVolumeBeforeMute) || undefined,
      volumeBeforeMute:
        readVolume('volumeBeforeMute' in data && data.volumeBeforeMute) || undefined,
      bpm: typeof bpm === 'number' && Number.isSafeInteger(bpm) && bpm > 0 ? bpm : null,
    };
  } catch {
    return defaultTempo;
  }
}

/** Save only explicit adjustments, never a default value during a score switch. */
export function rememberTempo(
  documentId: string | undefined,
  preferences: TempoPreferences,
  store?: ScoreMemoryStore,
) {
  if (!documentId) return;
  try {
    (store ?? localStorage).setItem(key(documentId), JSON.stringify(preferences));
  } catch {
    // Practice controls remain usable when browser storage is disabled.
  }
}
