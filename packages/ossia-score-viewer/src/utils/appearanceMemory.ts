import type { ScoreMemoryStore } from '../scoreMemory.ts';
/** One browser-wide switch and a separate minimap preference per document. */
export const controlsKey = 'ossia:score-controls';

export function minimapKey(documentId: string | null) {
  return documentId ? 'ossia:minimap:' + documentId : null;
}

/** Missing or invalid settings retain the default for their scope. */
export function readAppearance(key: string | null, store?: ScoreMemoryStore) {
  const initial = key === controlsKey;
  if (!key) return initial;
  try {
    const value = (store ?? localStorage).getItem(key);
    return value === 'true' || value === 'false' ? value === 'true' : initial;
  } catch {
    return initial;
  }
}

/** Storage may be unavailable in a private browsing context. */
export function rememberAppearance(key: string | null, value: boolean, store?: ScoreMemoryStore) {
  if (!key) return;
  try {
    (store ?? localStorage).setItem(key, String(value));
  } catch {
    // The caller keeps the in-memory preference.
  }
}
