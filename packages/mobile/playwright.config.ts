/// <reference types="node" />
import { defineConfig } from '@playwright/test';

const baseURL = 'http://127.0.0.1:5283';
export default defineConfig({
  testDir: './tests',
  testMatch: '**/*.spec.ts',
  use: {
    baseURL,
    channel: 'chrome',
    locale: 'zh-CN',
    viewport: { width: 390, height: 844 },
    hasTouch: true,
    trace: 'retain-on-failure',
  },
  webServer: {
    command: 'pnpm dev --port 5283',
    url: baseURL,
    reuseExistingServer: !process.env.CI,
  },
});
