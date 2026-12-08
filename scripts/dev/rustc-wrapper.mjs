import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export function rustcDevEnvironment(root) {
  const source = path.join(root, 'packages/desktop/scripts/rustc-dev.rs');
  const hash = createHash('sha256').update(fs.readFileSync(source)).digest('hex').slice(0, 16);
  const directory = path.join(root, 'target/ossia-dev-tools');
  const executable = path.join(directory, `rustc-wrapper-${hash}.exe`);
  fs.mkdirSync(directory, { recursive: true });
  if (!fs.existsSync(executable)) {
    const temporary = path.join(directory, `rustc-wrapper-${hash}-${process.pid}.exe`);
    try {
      const result = spawnSync('rustc', ['--edition', '2021', source, '-o', temporary], {
        stdio: 'inherit',
      });
      if (result.error) throw result.error;
      if (result.status !== 0) throw new Error('Failed to compile the development rustc wrapper');
      try {
        fs.renameSync(temporary, executable);
      } catch (error) {
        if (!fs.existsSync(executable)) throw error;
      }
    } finally {
      fs.rmSync(temporary, { force: true });
    }
  }
  return {
    ...process.env,
    OSSIA_PREVIOUS_RUSTC_WRAPPER: process.env.RUSTC_WRAPPER,
    OSSIA_STOP_DEV_MCP_SCRIPT: path.join(root, 'packages/desktop/scripts/stop-dev-mcp.ps1'),
    RUSTC_WRAPPER: executable,
  };
}
