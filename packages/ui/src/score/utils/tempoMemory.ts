/** Practice preferences shared by the versions of a score. Null BPM follows playback. */
export interface TempoPreferences {
  rate: number;
  volume: number;
  bpm: number | null;
  accents: number[];
  visual: boolean;
}

const defaults: TempoPreferences = { rate: 1, volume: 50, bpm: null, accents: [0], visual: false };
const key = (documentId: string) => `ossia:tempo:v1:${documentId}`;

/** Keep transport state and score-derived meter out of persistent storage. */
export function readTempo(documentId: string | undefined): TempoPreferences {
  if (!documentId) return defaults;
  try {
    const data: unknown = JSON.parse(localStorage.getItem(key(documentId)) ?? 'null');
    if (!data || typeof data !== 'object') return defaults;
    const rate = 'rate' in data ? data.rate : null;
    const volume = 'volume' in data ? data.volume : null;
    const bpm = 'bpm' in data ? data.bpm : null;
    const accents = 'accents' in data ? data.accents : null;
    return {
      visual: 'visual' in data && data.visual === true,
      accents:
        Array.isArray(accents) && accents.every((n) => Number.isInteger(n) && n >= 0 && n < 255)
          ? accents
          : defaults.accents,
      rate: typeof rate === 'number' && rate >= 0.25 && rate <= 2 ? rate : defaults.rate,
      volume: typeof volume === 'number' && volume >= 0 && volume <= 100 ? volume : defaults.volume,
      bpm: typeof bpm === 'number' && Number.isSafeInteger(bpm) && bpm > 0 ? bpm : null,
    };
  } catch {
    return defaults;
  }
}

/** Save only explicit adjustments, never a default value during a score switch. */
export function rememberTempo(documentId: string | undefined, preferences: TempoPreferences) {
  if (!documentId) return;
  try {
    localStorage.setItem(key(documentId), JSON.stringify(preferences));
  } catch {
    // Practice controls remain usable when browser storage is disabled.
  }
}
