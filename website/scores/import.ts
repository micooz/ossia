import type { ScoreMemorySnapshot, ViewerScore } from '@ossia/viewer';
import { createUuid } from '@ossia/viewer/utils/uuid.ts';

type Score = Pick<ViewerScore, 'slug' | 'revision'>;

/** Only downloaded files contain source. The loopback receiver accepts references only. */
export async function offlinePackage(score: ViewerScore, snapshot: ScoreMemorySnapshot) {
  if (!score.editableSource || snapshot.sourceHash !== score.render.manifest.sourceHash)
    throw new Error('Missing or inconsistent score source');
  const { slug, revision, title } = score;
  const embedded = { ...(await score.editableSource()), title };
  const file = new Blob([JSON.stringify({ v: 1, slug, revision, snapshot, embedded })], {
    type: 'application/json',
  });
  if (file.size > 56 * 1024 * 1024) throw new Error('Score package is too large');
  const type = 'application/octet-stream';
  if (typeof CompressionStream === 'undefined') {
    const { gzipSync } = await import('fflate');
    const compressed = gzipSync(new Uint8Array(await file.arrayBuffer()));
    return new Blob([compressed.slice().buffer], { type });
  }
  const stream = file.stream().pipeThrough(new CompressionStream('gzip'));
  return new Response(stream, { headers: { 'Content-Type': type } }).blob();
}

function scorePackage({ slug, revision }: Score, snapshot: ScoreMemorySnapshot) {
  return new Blob([JSON.stringify({ v: 1, slug, revision, snapshot })], {
    type: 'application/json',
  });
}

/** Only development sites with a local relay use the isolated scheme. */
export function scoreScheme(development: boolean, platform: string) {
  return development && /^(Mac|Win)/.test(platform) ? 'ossia-dev' : 'ossia';
}

/** Deliver private practice data only to the app that received the deep link. */
export async function openScore(
  score: Score,
  read: () => Promise<ScoreMemorySnapshot>,
  signal: AbortSignal,
  onConnected: () => void,
) {
  const session = createUuid();
  const params = new URLSearchParams({ v: '1', session, revision: score.revision });
  // Keep this navigation synchronous with the click, including on a cold start.
  const link = document.createElement('a');
  const scheme = scoreScheme(import.meta.env.DEV, navigator.platform);
  link.href = scheme + '://import/' + encodeURIComponent(score.slug) + '?' + params;
  link.click();
  const snapshot = read().catch(() => null);
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(session));
  const key = Array.from(new Uint8Array(digest), (n) => n.toString(16).padStart(2, '0')).join('');
  const url = 'http://127.0.0.1:3213/v1/import/' + key;
  const request: RequestInit = {
    cache: 'no-store',
    credentials: 'omit',
    redirect: 'error',
    referrerPolicy: 'no-referrer',
    signal,
  };
  // Refused connections are expected before the desktop listener starts. Don't
  // retry a POST: a lost response does not tell us whether the import succeeded.
  for (const delay of [0, 200, 400, 800, 1200, 1800, 2400, 3200, 4000]) {
    if (delay) await new Promise((resolve) => setTimeout(resolve, delay));
    if (signal.aborted) return;
    const response = await fetch(url, request).catch(() => null);
    if (!response || response.status === 404) continue;
    if (response.status !== 426 && !response.ok) return 'connect';
    const hello = await response.json();
    if (hello?.session !== session) return 'connect';
    if (
      response.status === 426 ||
      hello.importProtocol !== 1 ||
      !Array.isArray(hello.supportedSnapshotVersions) ||
      !hello.supportedSnapshotVersions.includes(1)
    )
      return 'update';
    if (hello.existing === true) return;
    if (hello.existing !== false) return 'connect';
    onConnected();
    const state = await snapshot;
    if (!state) return 'failed';
    const body = scorePackage(score, state);
    const result = await fetch(url, { ...request, method: 'POST', body });
    if (result.status === 426) return 'update';
    if (!result.ok || (await result.json())?.ok !== true) return 'failed';
    return;
  }
  return 'unconfirmed';
}
