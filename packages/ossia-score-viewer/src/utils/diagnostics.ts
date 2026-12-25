import type { BrowserDiagnostic, BrowserFailure } from '../generated/protocol.ts';

type Reporter = (
  failure: BrowserFailure,
  error?: unknown,
  details?: Partial<Omit<BrowserDiagnostic, 'failure'>>,
) => void;

let host: { report: Reporter; documentId: () => string | null } | undefined;

/** Only the editor installs a reporter. Static scores never contact a diagnostic service. */
export function configureDiagnostics(report: Reporter, documentId: () => string | null) {
  host = { report, documentId };
}

export function documentIdFromLocation() {
  return host?.documentId() ?? null;
}

export const reportBrowserFailure: Reporter = (...args) => host?.report(...args);
