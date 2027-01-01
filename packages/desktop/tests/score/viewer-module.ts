import type { Page } from '@playwright/test';

/** Reuse the exact URL Vite loaded so imports share the app's module instance. */
export function viewerModuleUrl(page: Page, file: string) {
  return page.evaluate((suffix) => {
    const entry = performance
      .getEntriesByType('resource')
      .find(({ name }) => new URL(name).pathname.endsWith(suffix));
    if (!entry) throw new Error(`Viewer module was not loaded: ${suffix}`);
    return entry.name;
  }, `/ossia-score-viewer/src/${file}`);
}
