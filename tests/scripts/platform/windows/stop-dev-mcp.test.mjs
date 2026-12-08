import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import path from 'node:path';

import { test } from 'vite-plus/test';

import { rustcDevEnvironment } from '../../../../scripts/dev/rustc-wrapper.mjs';

const script = path.resolve('packages/desktop/scripts/stop-dev-mcp.ps1');

test.skipIf(process.platform !== 'win32')(
  'recognizes the MCP subcommand without confusing option values',
  () => {
    const code = `
    . '${script.replaceAll("'", "''")}' -FunctionsOnly
    @(
      (Test-McpCommand '"C:\\ossia.exe" mcp --home "C:\\scores"')
      (Test-McpCommand '"C:\\ossia.exe" --home "C:\\scores" --port=3211 mcp')
      (Test-McpCommand '"C:\\ossia.exe" --home mcp serve')
      (Test-McpCommand '"C:\\ossia.exe" guide --document mcp')
      (Test-McpCommand '"C:\\ossia.exe" --no-main-window')
    ) | ConvertTo-Json -Compress
  `;
    const result = execFileSync(
      'powershell.exe',
      ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', code],
      {
        encoding: 'utf8',
      },
    );
    assert.deepEqual(JSON.parse(result), [true, true, false, false, false]);
  },
  30_000,
);

test.skipIf(process.platform !== 'win32')(
  'forwards Rust arguments longer than the Windows batch limit',
  () => {
    const env = rustcDevEnvironment(process.cwd());
    delete env.OSSIA_PREVIOUS_RUSTC_WRAPPER;
    const args = ['rustc', '--print', 'cfg'];
    for (let i = 0; i < 800; i++) args.push('--cfg', `ossia_test_${i}`);
    assert.ok(args.join(' ').length > 8191);
    const result = execFileSync(env.RUSTC_WRAPPER, args, { encoding: 'utf8', env });
    assert.match(result, /ossia_test_799/);
  },
);
