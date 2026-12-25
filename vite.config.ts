// Vite+ owns workspace formatting, lint and development checks.
import { defineConfig } from 'vite-plus';

export default defineConfig({
  test: {
    exclude: [
      '**/node_modules/**',
      '**/target/**',
      '.bench/**',
      '.docs/**',
      'packages/ui/tests/**/*.spec.ts',
      'website/tests/**/*.spec.ts',
    ],
  },
  staged: {
    '*': 'vp check --fix',
  },
  fmt: {
    singleQuote: true,
    semi: true,
    sortImports: {},
    ignorePatterns: [
      '.docs/',
      'benchmarks/**/*.json',
      'packages/ui/src/generated/',
      'packages/ossia-score-viewer/src/generated/',
      'website/dist/',
      'website/public/scores/',
      'tests/fixtures/',
      'vendor/',
      'packages/desktop/src-tauri/{target,gen,icons}/',
      'packages/*/dist/',
      'pnpm-lock.yaml',
    ],
  },
  lint: {
    ignorePatterns: [
      '.docs/',
      'packages/ui/src/generated/',
      'packages/ossia-score-viewer/src/generated/',
      'website/dist/',
      'website/public/scores/',
      'tests/fixtures/',
      'vendor/',
      'packages/desktop/src-tauri/{target,gen}/',
      'packages/*/dist/',
    ],
    options: { typeAware: true, typeCheck: true },
  },
});
