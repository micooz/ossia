import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { setTimeout as delay } from 'node:timers/promises';

import { OSSIA_SOURCE } from './download-source.mjs';

/** Validate a public asset without transferring its body. */
export async function checkAvailability(url, size) {
  let response;
  for (let attempt = 0; attempt < 4; attempt++) {
    if (attempt) await delay(250 * 2 ** (attempt - 1));
    try {
      response = await fetch(url, { method: 'HEAD', signal: AbortSignal.timeout(30_000) });
      if (response.status < 500 && ![408, 429].includes(response.status)) break;
    } catch (error) {
      if (attempt === 3 || !(error instanceof TypeError || error.name === 'TimeoutError'))
        throw new Error(`${url}: ${error.message}`, { cause: error });
    }
  }
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  if (response.headers.get('content-length') !== String(size))
    throw new Error(`${url}: missing or incorrect Content-Length`);
}

/** Check dependency availability; optionally hash every public file. */
export async function verifyDependencies({ entries, baseUrl, full = false } = {}) {
  entries ??= JSON.parse(
    execFileSync(
      'cargo',
      ['run', '--quiet', '-p', 'ossia-backend', '--bin', 'dependency-manifest'],
      {
        encoding: 'utf8',
      },
    ),
  );
  const base = (baseUrl || process.env.OSSIA_RELEASES_URL || OSSIA_SOURCE).replace(/\/$/, '');
  for (const entry of entries) {
    const url = `${base}/dependencies/${entry.path}`;
    if (!full) {
      await checkAvailability(url, entry.size);
      console.log(`available ${entry.path}`);
      continue;
    }
    const response = await fetch(url, { signal: AbortSignal.timeout(1_800_000) });
    if (!response.ok || !response.body) throw new Error(`${url}: HTTP ${response.status}`);
    const hash = createHash('sha256');
    let size = 0;
    for await (const chunk of response.body) {
      size += chunk.length;
      if (size > entry.size) throw new Error(`${url}: size exceeds expected`);
      hash.update(chunk);
    }
    if (size !== entry.size || hash.digest('hex') !== entry.sha256)
      throw new Error(`${url}: size or SHA-256 mismatch`);
    console.log(`verified ${entry.path}`);
  }
}
