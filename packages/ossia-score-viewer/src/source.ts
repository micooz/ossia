import type { RenderGeometry, RenderReference, ScorePlayback } from './generated/protocol.ts';
import type { ScoreSource } from './utils/api.ts';

/** One immutable published revision and the resources for that revision. */
export interface ViewerScore extends ScoreSource {
  slug: string;
  title: { zh: string; en: string };
  revision: string;
  author?: ViewerScore['title'];
  rights?: {
    composition: 'public-domain';
    edition: string;
    sourceUrl: string;
    adaptation: ViewerScore['title'];
    license?: { credit: string; name: string; url: string };
  };
  render: RenderReference;
  audioBase: URL;
  /** Download the published editable score without reading the viewer’s private state. */
  packageUrl?: URL;
}

/** Resolve all assets for a score on mount. The viewer cancels pending reads on unmount. */
export type ViewerSource = (signal: AbortSignal) => Promise<ViewerScore>;

interface PublishedScore extends Pick<
  ViewerScore,
  'slug' | 'title' | 'revision' | 'render' | 'author' | 'rights'
> {
  schemaVersion: number;
  import?: { package: string; sha256: string; bytes: number };
}

/** Read a static score without an Ossia server. The audio directory can be shared by all scores. */
export function createStaticSource(
  url: URL,
  audioBase = new URL('../../audio/', url),
): ViewerSource {
  return async (signal) => {
    const response = await fetch(url, { signal, cache: 'no-cache' });
    if (!response.ok) throw new Error(`manifest.json (HTTP ${response.status})`);
    const data: PublishedScore = await response.json();
    if (
      data?.schemaVersion !== 1 ||
      !data.slug ||
      !data.revision ||
      !data.title?.zh ||
      !data.title.en ||
      !data.render?.renderKey ||
      !data.render.manifest?.pages?.length
    )
      throw new Error('Invalid or unsupported score manifest');
    const { slug, title, revision } = data;
    async function resource(file: string, pageSignal?: AbortSignal) {
      const path = new URL(file, url);
      path.searchParams.set('v', revision);
      const response = await fetch(path, { signal: pageSignal ?? signal });
      if (!response.ok) throw new Error(`${file} (HTTP ${response.status})`);
      return response;
    }
    const { render, api } = createSnapshotSource(
      data.render,
      revision,
      resource,
      (page) => `pages/${page}.svg`,
    );
    return {
      ...api,
      slug,
      title,
      revision,
      render,
      audioBase,
      author: data.author,
      rights: data.rights,
      packageUrl:
        data.import?.package === 'score.ossia' &&
        /^[0-9a-f]{64}$/.test(data.import.sha256) &&
        Number.isSafeInteger(data.import.bytes) &&
        data.import.bytes > 0
          ? new URL('score.ossia?v=' + data.import.sha256, url)
          : undefined,
    };
  };
}

/** A new sound assignment can change the snapshot without changing the engraving.
 * Validate the original identity before mapping a resource to its cache key. */
export function createSnapshotSource(
  original: RenderReference,
  renderKey: string,
  resource: (file: string, signal?: AbortSignal) => Promise<Response>,
  pagePath: (page: number) => string,
) {
  async function read(key: string, file: string, signal?: AbortSignal) {
    if (key !== renderKey) throw new Error('Score revision changed');
    return resource(file, signal);
  }
  async function data<T extends ScorePlayback | RenderGeometry>(
    key: string,
    file: string,
  ): Promise<T> {
    const result: T = await (await read(key, file)).json();
    if (
      result.renderKey !== original.renderKey ||
      !result.sourceHash ||
      result.sourceHash !== original.manifest.sourceHash
    )
      throw new Error(`Inconsistent score data in ${file}`);
    return { ...result, renderKey };
  }
  const api: ScoreSource = {
    geometry: (key) => data<RenderGeometry>(key, 'geometry.json'),
    playback: (key) => data<ScorePlayback>(key, 'playback.json'),
    page: async (key, page, signal) => (await read(key, pagePath(page), signal)).blob(),
  };
  return { render: { ...original, renderKey }, api };
}
