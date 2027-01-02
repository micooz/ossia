// Vite+ owns workspace formatting, lint and development checks.
import { defineConfig } from 'vite-plus';

export default defineConfig({
  test: {
    exclude: [
      '**/node_modules/**',
      '**/target/**',
      '.bench/**',
      '.docs/**',
      'packages/desktop/tests/**/*.spec.ts',
      'packages/mobile/tests/**/*.spec.ts',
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
      'packages/desktop/src/generated/',
      'packages/ossia-score-viewer/src/generated/',
      'website/dist/',
      'website/public/scores/',
      'tests/fixtures/',
      'vendor/',
      'packages/{desktop,mobile}/src-tauri/{target,gen,icons}/',
      'packages/*/dist/',
      'pnpm-lock.yaml',
    ],
  },
  lint: {
    ignorePatterns: [
      '.docs/',
      'packages/desktop/src/generated/',
      'packages/ossia-score-viewer/src/generated/',
      'website/dist/',
      'website/public/scores/',
      'tests/fixtures/',
      'vendor/',
      'packages/{desktop,mobile}/src-tauri/{target,gen}/',
      'packages/*/dist/',
    ],
    overrides: [
      {
        files: ['packages/desktop/src/{library,score,components,lib}/**/*.{ts,tsx}'],
        rules: {
          'no-restricted-imports': ['error', { patterns: ['@tauri-apps/*'] }],
        },
      },
    ],
    options: { typeAware: true, typeCheck: true },
  },
});
