import type { ScoreSource } from '@ossia/viewer';
import type { RenderGeometry, ScorePlayback } from '@ossia/viewer/protocol';

import type { Opened } from '../bridge.ts';

/** Use edition URLs for immutable resources and score keys for practice preferences. */
export function localScore({ entry, render, edition }: Opened) {
  const viewKey = entry.id + ':' + render.renderKey;
  // Replacing a sound assignment need not change the engraving. Isolate the
  // resource cache by download, but keep practice preferences on the score.
  const renderKey = viewKey + ':' + edition;
  const base = 'score://localhost/' + edition + '/';
  async function read(key: string, file: string, signal?: AbortSignal) {
    if (key !== renderKey) throw new Error('Score changed');
    const response = await fetch(base + file, { signal });
    if (!response.ok) throw new Error('Missing score resource');
    return response;
  }
  async function data<T extends RenderGeometry | ScorePlayback>(key: string, file: string) {
    const result: T = await (await read(key, file)).json();
    if (result.renderKey !== render.renderKey || result.sourceHash !== render.manifest.sourceHash)
      throw new Error('Inconsistent score data');
    return { ...result, renderKey };
  }
  const api: ScoreSource = {
    async page(key, page, signal) {
      return (await read(key, page + '.svg', signal)).blob();
    },
    geometry: (key) => data<RenderGeometry>(key, 'geometry.json'),
    playback: (key) => data<ScorePlayback>(key, 'playback.json'),
  };
  return { api, render: { ...render, renderKey }, viewKey, audioBase: new URL(base + 'audio/') };
}
