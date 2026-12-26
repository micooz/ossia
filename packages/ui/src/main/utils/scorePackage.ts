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
    await invoke('management_drop_score', new Uint8Array(await file.arrayBuffer()));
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
