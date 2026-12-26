import { createHash } from 'node:crypto';
import { appendFileSync } from 'node:fs';
import { setTimeout as delay } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';

import { parseTag } from '../release/version.mjs';

async function github(path, body) {
  const response = await fetch('https://api.github.com/repos/micooz/ossia/actions' + path, {
    method: body ? 'POST' : 'GET',
    headers: {
      Authorization: 'Bearer ' + process.env.GH_TOKEN,
      'X-GitHub-Api-Version': '2026-03-10',
      Accept: 'application/vnd.github+json',
    },
    body: body && JSON.stringify(body),
    redirect: 'error',
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) throw new Error('Controller API returned ' + response.status);
  if (!path.endsWith('/cancel')) return response.json();
}

// The App key is scoped to main. A tag can only request a package from that
// controller and may only consume its own dispatch for this exact revision.
export async function dispatchRelease(env, api = github, sleep = delay) {
  const { GITHUB_SHA: sha, GITHUB_REF_NAME: tag, TAG_OBJECT, DOCS_HASH } = env;
  parseTag(tag);
  if (!/^[a-f0-9]{40}$/.test(TAG_OBJECT) || !/^[a-f0-9]{64}$/.test(DOCS_HASH))
    throw new Error('Missing release identity');
  const binding = createHash('sha256')
    .update(
      JSON.stringify([env.GITHUB_RUN_ID, env.GITHUB_RUN_ATTEMPT, sha, tag, TAG_OBJECT, DOCS_HASH]),
    )
    .digest('hex');
  const { workflow_run_id: id } = await api('/workflows/mini-release.yml/dispatches', {
    ref: 'main',
    inputs: { tag, binding },
  });
  if (!Number.isSafeInteger(id) || id <= 0) throw new Error('No controller receipt');
  const path = '/runs/' + id;
  const cancel = () => {
    void api(path + '/cancel', {}).finally(() => process.exit(130));
  };
  process.once('SIGINT', cancel);
  process.once('SIGTERM', cancel);
  let finished = false;
  try {
    const start = Date.now();
    for (;;) {
      const run = await api(path);
      finished = run.status === 'completed';
      if (
        run.id !== id ||
        run.run_attempt !== 1 ||
        run.head_branch !== 'main' ||
        run.head_sha !== sha ||
        run.event !== 'workflow_dispatch' ||
        run.path !== '.github/workflows/mini-release.yml'
      )
        throw new Error('Controller revision mismatch');
      if (finished) {
        if (run.conclusion !== 'success' || run.display_title !== `Package ${tag} ${binding}`)
          throw new Error('Unverified controller result');
        return { id, binding };
      }
      if (run.status === 'queued' && Date.now() - start > 120000)
        throw new Error('Controller queue timeout');
      await sleep(15000);
    }
  } finally {
    process.off('SIGINT', cancel);
    process.off('SIGTERM', cancel);
    if (!finished)
      await api(path + '/cancel', {}).catch(() =>
        console.warn('Controller cancellation unconfirmed'),
      );
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { id, binding } = await dispatchRelease(process.env);
  appendFileSync(process.env.GITHUB_OUTPUT, `id=${id}\nbinding=${binding}\n`);
}
