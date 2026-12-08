import { expect, type Page } from '@playwright/test';

import { installManagementBridge } from './management-bridge.ts';
import { managementData } from './management-data.ts';
import { createModelBridge } from './management-models.ts';

/** Install the management window bridge with isolated preferences and Agent state. */
export async function mockManagement(
  page: Page,
  options: Parameters<typeof managementData>[0] = {},
) {
  const payload = JSON.stringify(managementData(options));
  await page.addInitScript({
    content: `(${installManagementBridge.toString()})(${JSON.stringify(payload)}, ${createModelBridge.toString()});`,
  });
}

/** Release the pending Agent mutation installed by {@link mockManagement}. */
export async function releaseAgentChange(page: Page) {
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as Window & { releaseAgentChange?: () => boolean }).releaseAgentChange?.() ??
          false,
      ),
    )
    .toBe(true);
}
