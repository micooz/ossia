import { cachedRequest, LruCache } from '@ossia/viewer/utils/cache.ts';

import type { RenderReference } from '../../generated/protocol.ts';
import type { Api } from './api.ts';
const VERSION_LIMIT = 24;
const versions = new LruCache<string, RenderReference>(VERSION_LIMIT);
const versionRequests = new Map<string, Promise<RenderReference>>();
function versionKey(documentId: string, versionId: string) {
  return `${documentId}:${versionId}`;
}

export function peekVersionRender(documentId: string | null, versionId: string | null) {
  if (!documentId || !versionId) return undefined;
  return versions.get(versionKey(documentId, versionId));
}

/** A failed page may belong to a render pruned by the backend. Keep newer renders intact. */
export function forgetVersionRender(
  documentId: string,
  versionId: string,
  render: RenderReference,
) {
  const key = versionKey(documentId, versionId);
  if (versions.peek(key) === render) versions.delete(key);
}

export function loadVersionRender(api: Api, documentId: string, versionId: string) {
  const key = versionKey(documentId, versionId);
  const cached = versions.get(key);
  if (cached) return Promise.resolve(cached);
  return cachedRequest(versionRequests, key, async () => {
    const job = await api.renderVersion(documentId, versionId);
    const render = await api.waitJob<RenderReference>(job);
    versions.set(key, render);
    return render;
  });
}
