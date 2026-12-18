import type { BrowserDiagnostic, BrowserFailure } from '../../generated/protocol.ts';
import { ApiError } from './api.ts';
import { documentIdFromLocation } from './endpoint.ts';

const lastSent = new Map<BrowserFailure, number>();

/** Report a fixed browser failure category to the local runtime. */
export function reportBrowserFailure(
  failure: BrowserFailure,
  error?: unknown,
  metrics: Omit<BrowserDiagnostic, 'failure' | 'documentId' | 'requestId'> = {},
  origin?: string | null,
) {
  const now = Date.now();
  if (now - (lastSent.get(failure) ?? 0) < 30_000) return;
  lastSent.set(failure, now);
  const uuid = (value: string | null) =>
    value && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(value)
      ? value
      : null;
  const documentId = uuid(documentIdFromLocation());
  const requestId = uuid(origin ?? (error instanceof ApiError ? error.requestId : null));
  if (failure !== 'event-recovered' && failure !== 'event-resync')
    console.warn('Ossia browser failure:', failure);
  void fetch('/api/v1/diagnostics/browser', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      failure,
      documentId,
      requestId,
      durationMs: metrics.durationMs,
      count: metrics.count,
      unmappedCount: metrics.unmappedCount,
      cachedCount: metrics.cachedCount,
      format: metrics.format,
    }),
    priority: 'low',
  }).catch(() => {});
}

/** Track an outage until the server actually accepts a new event subscription. */
export function streamDiagnostics(signal: AbortSignal) {
  let since: number | undefined;
  return (
    state:
      | 'connected'
      | 'event-connect'
      | 'event-read'
      | 'event-parse'
      | 'event-oversize'
      | 'event-resync'
      | 'snapshot-load',
    requestId?: string | null,
    error?: unknown,
  ) => {
    if (signal.aborted) return;
    if (state === 'connected') {
      if (since !== undefined) {
        reportBrowserFailure(
          'event-recovered',
          undefined,
          { durationMs: Math.min(0xffffffff, Math.round(performance.now() - since)) },
          requestId,
        );
        since = undefined;
      }
      return;
    }
    if (state !== 'event-resync') since ??= performance.now();
    reportBrowserFailure(state, error, {}, requestId);
  };
}
