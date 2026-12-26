import assert from 'node:assert/strict';

import { test } from 'vite-plus/test';

import { routeMini } from '../../../scripts/ci/mini.mjs';

const env = {
  GITHUB_RUN_ID: '8',
  GITHUB_RUN_ATTEMPT: '2',
  GITHUB_SHA: 'a'.repeat(40),
  GITHUB_EVENT_NAME: 'push',
  GITHUB_REF: 'refs/heads/main',
  GITHUB_REPOSITORY: 'micooz/ossia',
  MINI_MODE: 'prefer',
  MINI_REVISION: 'b'.repeat(40),
  MINI_TOKEN: 'test',
};
const runner = {
  id: 3,
  name: 'ossia-m6',
  busy: false,
  status: 'online',
  labels: ['self-hosted', 'macOS', 'ARM64', 'ossia-m6'].map((name) => ({ name })),
};
const child = {
  id: 4,
  run_attempt: 1,
  head_sha: env.MINI_REVISION,
  event: 'workflow_dispatch',
  display_title: 'Ossia 8.2 ' + env.GITHUB_SHA,
  path: '.github/workflows/check.yml',
  status: 'completed',
  conclusion: 'success',
};
const job = {
  name: 'mac',
  runner_id: 3,
  status: 'in_progress',
  conclusion: 'success',
  steps: [
    'Preflight',
    'Validate source',
    'Download source',
    'Fetch trusted main',
    'Check macOS',
  ].map((name) => ({
    name,
    conclusion: 'success',
  })),
};

async function simulate({
  overrides = {},
  run = child,
  jobs = [job],
  machine = () => runner,
  broken,
} = {}) {
  let clock = 0;
  const calls = [];
  async function api(path, body) {
    calls.push(path);
    if (broken === path) throw new Error('unavailable');
    switch (path) {
      case '/runners':
        return { runners: [machine(calls.length)] };
      case '/workflows/check.yml/dispatches':
        assert.deepEqual(body, {
          ref: 'main',
          inputs: overrides.MINI_TAG
            ? {
                parent: '8',
                attempt: '2',
                sha: env.GITHUB_SHA,
                expires: '120',
                tag: overrides.MINI_TAG,
                binding: overrides.MINI_BINDING,
              }
            : overrides.GITHUB_EVENT_NAME === 'workflow_dispatch'
              ? { parent: 'smoke', attempt: '8', sha: env.GITHUB_SHA, expires: '120' }
              : { parent: '8', attempt: '2', sha: env.GITHUB_SHA, expires: '120' },
        });
        return { workflow_run_id: 4 };
      case '/runs/4':
        return typeof run === 'function' ? run(clock) : run;
      case '/runs/4/jobs':
        return { jobs };
      case '/runs/4/cancel':
        return;
      default:
        throw Error('unexpected request');
    }
  }
  const result = await routeMini(
    { ...env, ...overrides },
    api,
    () => clock,
    async (ms) => {
      clock += ms;
    },
  );
  return { ...result, clock, calls };
}

test('untrusted events and disabled routes never contact the private repository', async () => {
  for (const overrides of [
    { GITHUB_EVENT_NAME: 'pull_request' },
    { GITHUB_REF: 'refs/heads/feature' },
    { GITHUB_REPOSITORY: 'fork/ossia' },
    { MINI_MODE: 'off' },
    { MINI_TOKEN: '' },
    { MINI_REVISION: '' },
  ]) {
    assert.deepEqual((await simulate({ overrides })).calls, []);
  }
});
test('busy, offline and mismatched workers immediately use hosted macOS', async () => {
  for (const change of [{ busy: true }, { status: 'offline' }, { labels: [] }, { name: 'other' }]) {
    const result = await simulate({ machine: () => ({ ...runner, ...change }) });
    assert.equal(result.route, 'hosted');
    assert.deepEqual(result.calls, ['/runners']);
  }
});
test('shadow dispatch does not wait for, cancel or accept the child result', async () => {
  const result = await simulate({ overrides: { MINI_MODE: 'shadow' } });
  assert.equal(result.route, 'hosted');
  assert.deepEqual(result.calls, ['/runners', '/workflows/check.yml/dispatches']);
});
test('prefer requires the exact private revision, request, worker and successful checks', async () => {
  assert.equal((await simulate()).route, 'passed');
  for (const run of [
    { ...child, head_sha: env.GITHUB_SHA },
    { ...child, run_attempt: 2 },
    { ...child, display_title: 'stale' },
    { ...child, conclusion: 'cancelled' },
  ]) {
    assert.equal((await simulate({ run })).route, 'failed');
  }
  for (const jobs of [
    [],
    [{ ...job, steps: [] }],
    [{ ...job, runner_id: 5 }],
    [{ ...job, conclusion: 'skipped' }],
  ]) {
    assert.equal((await simulate({ jobs })).route, 'failed');
  }
});
test('only an infrastructure failure can select the backup after a failed step', async () => {
  for (const name of [
    'Preflight',
    'Validate source',
    'Download source',
    'Fetch trusted main',
    'Check macOS',
  ]) {
    const result = await simulate({
      run: { ...child, conclusion: 'failure' },
      jobs: [{ ...job, conclusion: 'failure', steps: [{ name, conclusion: 'failure' }] }],
    });
    assert.equal(
      result.route,
      ['Preflight', 'Download source'].includes(name) ? 'hosted' : 'failed',
    );
  }
});
test('cancel precisely the dispatched child on queue, disconnect or runtime timeout', async () => {
  const run = { ...child, status: 'in_progress', conclusion: null };
  for (const [options, expected] of [
    [{ jobs: [] }, 75000],
    [{ machine: (n) => (n === 1 ? runner : { ...runner, status: 'offline' }) }, 90000],
    [{}, 1500000],
  ]) {
    const result = await simulate({ run, ...options });
    assert.equal(result.route, 'hosted');
    assert.equal(result.clock, expected);
    assert.equal(result.calls.at(-1), '/runs/4/cancel');
  }
});
test('the hosted path remains available on API errors', async () => {
  for (const broken of ['/runners', '/workflows/check.yml/dispatches', '/runs/4', '/runs/4/jobs']) {
    assert.equal((await simulate({ broken })).route, 'hosted');
  }
});

test('a matching active runner with delayed step logs has already accepted the job', async () => {
  const result = await simulate({
    run: { ...child, status: 'in_progress', conclusion: null },
    jobs: [{ ...job, conclusion: null, steps: [] }],
    machine: (n) => (n === 1 ? runner : { ...runner, status: 'offline' }),
  });
  assert.equal(result.reason, 'offline');
  assert.equal(result.clock, 90000);
});

test('only the main diagnostics workflow can request a source-free probe while disabled', async () => {
  const overrides = { GITHUB_EVENT_NAME: 'workflow_dispatch', MINI_MODE: 'off' };
  assert.deepEqual((await simulate({ overrides })).calls, []);
  overrides.GITHUB_WORKFLOW_REF =
    'micooz/ossia/.github/workflows/mini-controller.yml@refs/heads/main';
  const run = { ...child, display_title: 'Ossia smoke.8 ' + env.GITHUB_SHA };
  const probe = {
    ...job,
    steps: job.steps.map((step, index) => (index < 2 ? step : { ...step, conclusion: 'skipped' })),
  };
  const result = await simulate({ overrides, run, jobs: [probe] });
  assert.equal(result.route, 'passed');
  assert.equal((await simulate({ overrides, run })).route, 'failed');
  assert.equal((await simulate({ jobs: [probe] })).route, 'failed');
});

test('a queued dispatch may briefly show the workflow name but must resolve to the exact title', async () => {
  const queued = { ...child, status: 'queued', conclusion: null, display_title: 'Mac mini' };
  const result = await simulate({ run: (clock) => (clock < 2000 ? queued : child) });
  assert.equal(result.route, 'passed');
  assert.equal(result.clock, 2000);
  assert.equal(result.calls.filter((path) => path === '/workflows/check.yml/dispatches').length, 1);
  assert.equal((await simulate({ run: queued })).reason, 'identity');
  for (const run of [
    { ...queued, head_sha: env.GITHUB_SHA },
    { ...queued, display_title: 'wrong' },
    { ...child, display_title: 'Mac mini' },
  ]) {
    const rejected = await simulate({ run });
    assert.equal(rejected.reason, 'identity');
    assert.equal(rejected.clock, 0);
  }
});

test('only a completed package and upload from the checked worker yield a release ID', async () => {
  const overrides = {
    GITHUB_EVENT_NAME: 'workflow_dispatch',
    GITHUB_WORKFLOW_REF: 'micooz/ossia/.github/workflows/mini-release.yml@refs/heads/main',
    MINI_TAG: 'v1.2.3-beta.4',
    MINI_BINDING: 'c'.repeat(64),
  };
  const steps = [
    ...job.steps.slice(0, -1),
    ...['Package macOS', 'Upload candidates'].map((name) => ({ name, conclusion: 'success' })),
  ];
  assert.equal((await simulate({ overrides, jobs: [{ ...job, steps }] })).id, 4);
  assert.equal((await simulate({ overrides })).id, undefined);
  for (const change of [
    { MINI_TAG: 'main' },
    { MINI_BINDING: 'bad' },
    { GITHUB_REF: 'refs/tags/v1.2.3' },
  ])
    assert.deepEqual((await simulate({ overrides: { ...overrides, ...change } })).calls, []);
  for (const name of ['Package macOS', 'Upload candidates']) {
    const failed = steps.map((s) => (s.name === name ? { name, conclusion: 'failure' } : s));
    assert.equal((await simulate({ overrides, jobs: [{ ...job, steps: failed }] })).id, undefined);
  }
});
