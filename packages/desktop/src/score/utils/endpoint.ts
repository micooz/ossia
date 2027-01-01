export function documentIdFromLocation(): string | null {
  const documentId = new URLSearchParams(location.search).get('documentId');
  return documentId?.trim() || null;
}

export function scoreDebugFlagsFromLocation(): Set<string> {
  const value = new URLSearchParams(location.search).get('debug') ?? '';
  return new Set(
    value
      .split(',')
      .map((flag) => flag.trim())
      .filter(Boolean),
  );
}

/** Build a score link while preserving the workspace URL and its options. */
export function scoreHref(documentId: string) {
  const url = new URL(location.href);
  url.searchParams.set('documentId', documentId);
  return url.href;
}

export function pushDocumentIdToLocation(documentId: string) {
  history.pushState(history.state, '', scoreHref(documentId));
}
