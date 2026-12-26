import assert from 'node:assert/strict';

import { test } from 'vite-plus/test';

import { dispatchRelease } from '../../../scripts/ci/dispatch-release.mjs';

const env = {
  GITHUB_RUN_ID: '42',
  GITHUB_RUN_ATTEMPT: '1',
  GITHUB_REF_NAME: 'v1.2.3',
  GITHUB_SHA: 'a'.repeat(40),
  TAG_OBJECT: 'b'.repeat(40),
  DOCS_HASH: 'c'.repeat(64),
};
async function request(inputs = env, change = {}) {
  let title;
  return dispatchRelease(inputs, async (path, body) => {
    if (path === '/workflows/mini-release.yml/dispatches') {
      assert.equal(body.ref, 'main');
      title = 'Package ' + body.inputs.tag + ' ' + body.inputs.binding;
      return { workflow_run_id: 9 };
    }
    assert.equal(path, '/runs/9');
    return {
      id: 9,
      head_branch: 'main',
      head_sha: env.GITHUB_SHA,
      event: 'workflow_dispatch',
      path: '.github/workflows/mini-release.yml',
      run_attempt: 1,
      status: 'completed',
      conclusion: 'success',
      display_title: title,
      ...change,
    };
  });
}
test('bind packaging to the exact run, attempt, tag object and offline documentation', async () => {
  const { id, binding } = await request();
  assert.equal(id, 9);
  for (const change of [
    { GITHUB_RUN_ID: '43' },
    { GITHUB_RUN_ATTEMPT: '2' },
    { TAG_OBJECT: 'd'.repeat(40) },
    { GITHUB_REF_NAME: 'v1.2.4' },
    { DOCS_HASH: 'e'.repeat(64) },
  ]) {
    assert.notEqual((await request({ ...env, ...change })).binding, binding);
  }
});
test('reject stale, failed and unrelated controllers', async () => {
  for (const change of [
    { head_sha: env.TAG_OBJECT },
    { id: 10 },
    { run_attempt: 2 },
    { head_branch: 'other' },
    { path: 'check.yml' },
    { display_title: 'Package' },
    { conclusion: 'failure' },
  ])
    await assert.rejects(request(env, change));
});
