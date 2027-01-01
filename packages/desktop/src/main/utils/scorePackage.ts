import { invoke } from '@tauri-apps/api/core';

type Inspection = { documentId: string } | { slug: string; digest: string };

/** The desktop confirms and reveals natively. The library confirms before compilation. */
export async function dropScorePackage(
  native: boolean,
  file: File,
  signal: AbortSignal,
  confirmSource: (slug: string) => boolean,
) {
  if (native) {
    const block = 1024 * 1024;
    for (let offset = 0; offset < file.size; offset += block) {
      if (signal.aborted) throw new DOMException('Cancelled', 'AbortError');
      const bytes = new Uint8Array(await file.slice(offset, offset + block).arrayBuffer());
      await invoke('management_drop_score', bytes, {
        headers: { 'x-ossia-offset': String(offset), 'x-ossia-total': String(file.size) },
      });
    }
    return;
  }
  async function send(query = ''): Promise<Inspection> {
    const response = await fetch('/api/v1/library/score-package' + query, {
      method: 'POST',
      credentials: 'omit',
      redirect: 'error',
      headers: { 'Content-Type': 'application/octet-stream' },
      body: file,
      signal,
    });
    if (response.status === 403) throw new Error('local-library-only');
    if (!response.ok) throw (await response.json()).error;
    return response.json();
  }
  const result = await send();
  if ('documentId' in result) return result;
  if (!confirmSource(result.slug)) return;
  const imported = await send('?confirm=' + encodeURIComponent(result.digest));
  if (!('documentId' in imported)) throw new Error('Missing document ID');
  return imported;
}

/** Desktop IPC and HTTP return the same structured package error. */
export function packageErrorReason(error: unknown) {
  if (!error || typeof error !== 'object' || !('detail' in error)) return;
  const { detail } = error;
  if (!detail || typeof detail !== 'object' || !('reason' in detail)) return;
  const { reason } = detail;
  if (reason === 'packageTooNew' || reason === 'packageTooOld' || reason === 'packageInvalid')
    return reason;
}
