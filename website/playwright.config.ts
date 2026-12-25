import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  outputDir: '../dist/website-test-results',
  use: {
    channel: 'chrome',
    baseURL: 'http://127.0.0.1:5368',
    locale: 'zh-CN',
    viewport: { width: 1280, height: 840 },
  },
  webServer: {
    command: 'pnpm -w preview:website --host 127.0.0.1 --port 5368 --strictPort',
    url: 'http://127.0.0.1:5368/scores/',
  },
});
