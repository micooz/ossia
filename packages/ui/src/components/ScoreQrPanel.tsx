export { ScoreQrPanel } from '@ossia/viewer/components/ScoreQrPanel.tsx';

function isLoopbackHost(hostname: string) {
  const normalized = hostname.toLowerCase().replace(/^\[|\]$/g, '');
  return normalized === 'localhost' || normalized === '::1' || normalized.startsWith('127.');
}

/** Builds a link that another device can use to open this score. */
export function lanScoreUrl(webBaseUrl: string | null, documentId: string | null) {
  if (!webBaseUrl || !documentId) return null;
  try {
    const base = new URL(webBaseUrl);
    if (!['http:', 'https:'].includes(base.protocol) || isLoopbackHost(base.hostname)) return null;
    const url = new URL('/scores', base);
    url.searchParams.set('documentId', documentId);
    return url.toString();
  } catch {
    return null;
  }
}
