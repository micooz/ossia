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
  /** A published, editable source is available for this revision. */
  editableSource?: () => Promise<{ ly: string; instruments: Record<string, string> }>;
}

/** Resolve all assets for a score on mount. The viewer cancels pending reads on unmount. */
export type ViewerSource = (signal: AbortSignal) => Promise<ViewerScore>;

interface PublishedScore extends Pick<
  ViewerScore,
  'slug' | 'title' | 'revision' | 'render' | 'author' | 'rights'
> {
  schemaVersion: number;
  import?: { source: string; sourceHash: string; instruments?: Record<string, string> };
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
    // Published sound overrides can change without a new engraving. Key the
    // shared page and playback caches by the entire public snapshot.
    const render = { ...data.render, renderKey: revision };
    async function resource(file: string, key: string, pageSignal?: AbortSignal) {
      if (key !== render.renderKey) throw new Error('Score revision changed');
      const path = new URL(file, url);
      path.searchParams.set('v', revision);
      const response = await fetch(path, { signal: pageSignal ?? signal });
      if (!response.ok) throw new Error(`${file} (HTTP ${response.status})`);
      return response;
    }
    async function read<T extends ScorePlayback | RenderGeometry>(
      file: string,
      key: string,
    ): Promise<T> {
      const result: T = await (await resource(file, key)).json();
      if (
        result.renderKey !== data.render.renderKey ||
        result.sourceHash !== render.manifest.sourceHash
      )
        throw new Error(`Inconsistent score data in ${file}`);
      return { ...result, renderKey: revision };
    }
    return {
      slug,
      title,
      revision,
      render,
      audioBase,
      author: data.author,
      rights: data.rights,
      editableSource:
        data.import?.source === 'score.ly' &&
        /^[0-9a-f]{64}$/.test(data.import.sourceHash) &&
        data.import.sourceHash === render.manifest.sourceHash
          ? async () => {
              const response = await resource('score.ly', revision);
              const bytes = await response.arrayBuffer();
              if (!bytes.byteLength || bytes.byteLength > 16 * 1024 * 1024)
                throw new Error('Invalid source size');
              const digest = await crypto.subtle.digest('SHA-256', bytes);
              const hash = Array.from(new Uint8Array(digest), (n) =>
                n.toString(16).padStart(2, '0'),
              ).join('');
              if (hash !== render.manifest.sourceHash) throw new Error('Score source changed');
              // Preserve an initial BOM so the packaged bytes still match the source digest.
              const ly = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
              return { ly, instruments: data.import?.instruments ?? {} };
            }
          : undefined,
      geometry: (key) => read<RenderGeometry>('geometry.json', key),
      playback: (key) => read<ScorePlayback>('playback.json', key),
      page: async (key, page, pageSignal) =>
        (await resource(`pages/${page}.svg`, key, pageSignal)).blob(),
    };
  };
}
