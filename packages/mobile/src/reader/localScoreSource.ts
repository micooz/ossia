import { createSnapshotSource } from '@ossia/viewer/source.ts';

import type { Opened } from '../bridge.ts';

/** Use edition URLs for immutable resources and score keys for practice preferences. */
export function localScore({ entry, render, edition }: Opened) {
  const viewKey = entry.id + ':' + render.renderKey;
  // Replacing a sound assignment need not change the engraving. Isolate the
  // resource cache by download, but keep practice preferences on the score.
  const renderKey = viewKey + ':' + edition;
  const base = 'score://localhost/' + edition + '/';
  async function read(file: string, signal?: AbortSignal) {
    // Retry a transient native read once, keeping both attempts on the pinned edition.
    const request = () => fetch(base + file, { signal });
    let response = await request().catch((error: unknown) => {
      if (signal?.aborted || !(error instanceof TypeError)) throw error;
      return null;
    });
    if (!response || response.status >= 500) response = await request();
    if (!response.ok) throw new Error('Missing score resource');
    return response;
  }
  return {
    ...createSnapshotSource(render, renderKey, read, (page) => page + '.svg'),
    viewKey,
    audioBase: new URL(base + 'audio/'),
  };
}
