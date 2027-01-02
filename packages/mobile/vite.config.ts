import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';

import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [
    react(),
    {
      name: 'ossia-ios-notices',
      apply: 'build',
      writeBundle(_options, bundle) {
        if (!existsSync('src-tauri/gen/apple/ossia-mobile_iOS')) return;
        const modules = Object.values(bundle).flatMap((output) =>
          output.type === 'chunk'
            ? Object.entries(output.modules)
                .filter(([, module]) => module.renderedLength > 0)
                .map(([id]) => id)
            : output.originalFileNames,
        );
        execFileSync(process.execPath, ['src-tauri/ios-notices.mjs', '--modules'], {
          input: JSON.stringify(modules),
        });
      },
    },
  ],
  server: {
    host: '127.0.0.1',
    port: 5183,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: { target: 'safari16' },
});
