export { ScoreQrPanel } from '@ossia/viewer/components/ScoreQrPanel.tsx';

function isLoopbackHost(hostname: string) {
  const normalized = hostname.toLowerCase().replace(/^\[|\]$/g, '');
  return normalized === 'localhost' || normalized === '::1' || normalized.startsWith('127.');
}

/** Only advertise an address another device can reach. */
export function lanLibraryUrl(webBaseUrl: string | null) {
  if (!webBaseUrl) return null;
  try {
    const base = new URL(webBaseUrl);
    if (!['http:', 'https:'].includes(base.protocol) || isLoopbackHost(base.hostname)) return null;
    return base.origin;
  } catch {
    return null;
  }
}

/** Builds a link that another device can use to open this score. */
export function lanScoreUrl(webBaseUrl: string | null, documentId: string | null) {
  const base = lanLibraryUrl(webBaseUrl);
  if (!base || !documentId) return null;
  const url = new URL('/scores', base);
  url.searchParams.set('documentId', documentId);
  return url.toString();
}
