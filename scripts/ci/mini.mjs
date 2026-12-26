import { appendFileSync } from 'node:fs';
import { setTimeout as delay } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';

const repo = 'https://api.github.com/repos/micooz/ossia-ci/actions';
const hosted = (reason) => ({ route: 'hosted', reason });
const failed = (reason) => ({ route: 'failed', reason });

async function request(path, body) {
  const response = await fetch(repo + path, {
    method: body ? 'POST' : 'GET',
    headers: {
      Authorization: 'Bearer ' + process.env.MINI_TOKEN,
      Accept: 'application/vnd.github+json',
      'X-GitHub-Api-Version': '2026-03-10',
    },
    body: body && JSON.stringify(body),
    redirect: 'error',
    signal: AbortSignal.timeout(10000),
  });
  if (!response.ok) throw new Error('GitHub API unavailable');
  if (!path.endsWith('/cancel')) return response.json();
}

/** Only infrastructure failures can select the hosted runner after dispatch. */
export async function routeMini(env, api = request, now = Date.now, sleep = delay) {
  const {
    GITHUB_RUN_ID: runId,
    GITHUB_RUN_ATTEMPT: runAttempt,
    GITHUB_SHA: sha,
    MINI_MODE: configuredMode,
  } = env;
  // A manual diagnostic can only request the worker's source-free probe.
  const smoke =
    env.GITHUB_EVENT_NAME === 'workflow_dispatch' &&
    env.GITHUB_WORKFLOW_REF ===
      'micooz/ossia/.github/workflows/mini-controller.yml@refs/heads/main';
  const release =
    env.GITHUB_EVENT_NAME === 'workflow_dispatch' &&
    env.GITHUB_WORKFLOW_REF === 'micooz/ossia/.github/workflows/mini-release.yml@refs/heads/main' &&
    /^v\d+\.\d+\.\d+(-beta\.\d+)?$/.test(env.MINI_TAG) &&
    /^[0-9a-f]{64}$/.test(env.MINI_BINDING);
  const parent = smoke ? 'smoke' : runId;
  const attempt = smoke ? runId : runAttempt;
  const mode = smoke ? 'prefer' : configuredMode;
  if (
    !['prefer', 'shadow'].includes(mode) ||
    (!smoke && !release && env.GITHUB_EVENT_NAME !== 'push') ||
    env.GITHUB_REF !== 'refs/heads/main' ||
    env.GITHUB_REPOSITORY !== 'micooz/ossia' ||
    !/^[0-9a-f]{40}$/.test(env.MINI_REVISION) ||
    !env.MINI_TOKEN
  )
    return hosted('disabled');

  const findRunner = async () =>
    (await api('/runners')).runners.find(
      (runner) =>
        runner.name === 'ossia-m6' &&
        ['self-hosted', 'macos', 'arm64', 'ossia-m6'].every((label) =>
          runner.labels.some(({ name }) => name.toLowerCase() === label),
        ),
    );
  let run;
  let finished = false;
  const abort = () => {
    if (run) void api(run + '/cancel', {}).finally(() => process.exit(130));
  };
  try {
    const runner = await findRunner();
    if (runner?.status !== 'online' || runner.busy !== false) return hosted('unavailable');
    const start = now();
    const inputs = { parent, attempt, sha, expires: String(Math.floor(start / 1000) + 120) };
    if (release) Object.assign(inputs, { tag: env.MINI_TAG, binding: env.MINI_BINDING });
    const { workflow_run_id: id } = await api('/workflows/check.yml/dispatches', {
      ref: 'main',
      inputs,
    });
    if (!Number.isSafeInteger(id) || id <= 0) return hosted('no-dispatch-receipt');
    if (mode === 'shadow') return hosted('shadow');
    run = '/runs/' + id;
    process.once('SIGINT', abort);
    process.once('SIGTERM', abort);
    let offline;
    let started = false;
    while (true) {
      const child = await api(run);
      if (
        child.id !== id ||
        child.run_attempt !== 1 ||
        child.head_sha !== env.MINI_REVISION ||
        child.event !== 'workflow_dispatch' ||
        child.path !== '.github/workflows/check.yml'
      )
        return failed('identity');
      // A queued dispatch initially reports the workflow name as its title.
      if (child.display_title !== `Ossia ${parent}.${attempt} ${sha}`) {
        if (
          child.status === 'queued' &&
          child.display_title === 'Mac mini' &&
          now() - start < 15000
        ) {
          await sleep(2000);
          continue;
        }
        return failed('identity');
      }
      const { jobs } = await api(run + '/jobs');
      const job = jobs.find(({ name }) => name === 'mac');
      const step = (name) => job?.steps?.find((s) => s.name === name)?.conclusion;
      if (job?.runner_id && job.runner_id !== runner.id) return failed('runner');
      if (
        step('Check macOS') === 'failure' ||
        step('Validate source') === 'failure' ||
        step('Fetch trusted main') === 'failure'
      )
        return failed('check');
      if (child.status === 'completed') {
        finished = true;
        if (
          step('Preflight') === 'failure' ||
          step('Download source') === 'failure' ||
          child.conclusion === 'timed_out'
        )
          return hosted('preflight-or-timeout');
        if (
          child.conclusion === 'success' &&
          job?.conclusion === 'success' &&
          job.runner_id === runner.id &&
          ['Preflight', 'Validate source'].every((name) => step(name) === 'success') &&
          [
            'Download source',
            'Fetch trusted main',
            ...(release ? ['Package macOS', 'Upload candidates'] : ['Check macOS']),
          ].every((name) => step(name) === (smoke ? 'skipped' : 'success'))
        ) {
          if (release) return { route: 'passed', reason: 'verified', id };
          return { route: 'passed', reason: 'verified' };
        }
        return failed('incomplete-or-failed');
      }
      // Step logs can lag the worker while GitHub uploads results.
      if (job?.runner_id === runner.id && job.status === 'in_progress') started = true;
      if (!started && now() - start >= 75000) return hosted('queue-timeout');
      if (now() - start >= (release ? 45 : 25) * 60000) return hosted('budget');
      if (started) {
        const live = await findRunner();
        if (live?.id === runner.id && live.status === 'online') offline = undefined;
        else offline ??= now();
        if (offline !== undefined && now() - offline >= 90000) return hosted('offline');
      }
      await sleep(started ? 15000 : 5000);
    }
  } catch {
    return hosted('api-unavailable');
  } finally {
    process.off('SIGINT', abort);
    process.off('SIGTERM', abort);
    if (run && !finished) {
      try {
        await api(run + '/cancel', {});
      } catch {
        console.warn('Could not confirm child cancellation');
      }
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { route, reason, id } = await routeMini(process.env);
  appendFileSync(process.env.GITHUB_OUTPUT, `route=${route}\nreason=${reason}\n`);
  if (id) appendFileSync(process.env.GITHUB_OUTPUT, `id=${id}\n`);
  console.log(`macOS route: ${route} (${reason})`);
}
