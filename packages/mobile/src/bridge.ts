import type {
  RenderReference,
  ScoreSettings,
  SampleInstrument,
  ScoreMarks,
  SelectionAnnotation,
  DrawingStroke,
} from '@ossia/viewer/protocol';
import { Channel, invoke, isTauri } from '@tauri-apps/api/core';

/** iPadOS can identify itself as a Mac when using desktop browsing. */
export const nativeLibrary =
  isTauri() &&
  (/iPhone|iPad|iPod/.test(navigator.platform) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1));

/** Points reserved for a one-finger return gesture in the native reader. */
export const backEdge = nativeLibrary ? 18 : 0;

/** A playback resource that cannot be used for this edition. */
export interface Issue {
  instrument?: SampleInstrument | null;
  reason: 'missing' | 'disabled' | 'damaged' | 'timeline' | 'interrupted' | 'storage' | 'noSpace';
}

/** The capabilities verified for this local copy. */
export interface Offline {
  state: 'readable' | 'preparing' | 'playable' | 'damaged';
  issues: Issue[];
}

/** Local index row. The URL identifies how to fetch a score, never a WebView destination. */
export interface Entry {
  id: string;
  title: { zh: string; en: string };
  url: string;
  kind: 'private' | 'public';
  pages: number;
  savedAt: number;
  libraryId?: string | null;
  scoreId?: string | null;
  importedAt?: number;
  modifiedAt?: number;
  draft?: boolean;
  versionId?: string | null;
  sequence?: number | null;
  retained?: boolean;
  versionSummary?: string | null;
  versionCreatedAt?: string | null;
  markKey?: string;
  marksPending?: boolean;
  archived?: boolean;
  copiedMarks?: number;
  protected?: boolean;
  markStatus?: MarkView['status'];
  offline?: Offline;
}

/** A verified edition with locally readable pages. Cached indicates an unavailable source. */
export interface Opened {
  entry: Entry;
  render: RenderReference;
  cached: boolean;
  settings?: ScoreSettings;
  edition: string;
  marks?: MarkView | null;
}

/** Release a pinned edition after leaving the reader. */
export const closeScore = (edition: string) => invoke<void>('close_score', { edition });
/** Reclaim unreferenced files, optionally removing one confirmed local revision. */
export const cleanStorage = (entry: Entry | null) =>
  invoke<number>('clean_storage', { target: entry && [entry.id, entry.savedAt] });

/** List saved scores without probing any source. */
export const listScores = () => invoke<Entry[]>('list_scores');
/** Validate scanned text before opening a score. */
export const openLink = (url: string) => invoke<Opened>('open_link', { url });
/** Open an indexed edition with no network access. */
export const openSaved = (id: string) => invoke<Opened>('open_saved', { id });
/** Redownload from the verified original library, even when the local pages are damaged. */
export const reopenScore = (id: string) => invoke<Opened>('reopen_score', { id });
/** Check one source and publish a complete replacement without switching the reader. */
export const refreshScore = (id: string) =>
  invoke<{ entry: Entry; updated: boolean }>('refresh_score', { id });
/** Recheck local files, including all samples, without contacting a source. */
export const verifyScores = () => invoke<Entry[]>('verify_scores');

/** Continue a pinned download even if the reader has returned to the library. */
export function prepareScore(edition: string, onProgress: (value: [number, number]) => void) {
  const progress = new Channel<[number, number]>(onProgress);
  return invoke<Offline>('prepare_score', { edition, progress });
}

/** Apply one local playback preference after any new bank is ready. */
export function saveSound(
  edition: string,
  change:
    | { instrument: { partId: string; value: SampleInstrument | null } }
    | { reverb: ScoreSettings['reverb'] | null },
  onProgress: (value: [number, number]) => void,
) {
  const progress = new Channel<[number, number]>(onProgress);
  return invoke<ScoreSettings>('save_sound', { edition, change, progress });
}

/** Scan in the native camera view. A cancellation leaves the library unchanged. */
export async function scanLink(hint: string, cancel: string) {
  try {
    const result = await invoke<{ content?: string }>('plugin:ossia-native|scan', {
      hint,
      cancel,
    });
    return result.content ?? null;
  } catch (error) {
    const message =
      error && typeof error === 'object' && 'message' in error ? error.message : error;
    return Promise.reject(message === 'cameraDenied' ? 'cameraDenied' : 'camera');
  }
}

/** Two original versions remain available even if the desktop edits again. */
export type MarkConflict =
  | {
      kind: 'annotation';
      id: string;
      local: SelectionAnnotation | null;
      remote: SelectionAnnotation | null;
    }
  | { kind: 'drawing'; id: string; page: number; local: DrawingStroke[]; remote: DrawingStroke[] };

/** The latest durable state of one layout, independent of playback preparation. */
export interface MarkView {
  generation: number;
  marks: ScoreMarks;
  conflicts: MarkConflict[];
  status: 'local' | 'pending' | 'synced' | 'conflict' | 'failed';
  pending: boolean;
  syncable: boolean;
  error: string | null;
}

/** Rebase an edit against changes received while the reader was busy. */
export const saveMarks = (
  key: string,
  previous: ScoreMarks,
  marks: ScoreMarks,
  resolution?: { id: string; local: boolean },
) => invoke<MarkView>('save_marks', { key, edit: { previous, marks, resolution } });

/** Contact only the verified owner of this exact score and version. */
export const syncMarks = (key: string) => invoke<MarkView>('sync_marks', { key });
