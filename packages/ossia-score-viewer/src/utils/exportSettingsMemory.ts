import { isExportFormat } from '../components/ExportParts.tsx';
import { defaultExportSettings, type ExportSettings } from '../components/exportSettings.ts';

const storageKey = (documentId: string) => `ossia:export-settings:v1:${documentId}`;

/** Reads optional export preferences stored for one score. */
export function readExportSettings(
  documentId: string,
  defaults: ExportSettings = defaultExportSettings,
): ExportSettings {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(storageKey(documentId)) ?? 'null');
    if (!value || typeof value !== 'object' || Array.isArray(value)) return { ...defaults };
    const stored = value as Record<string, unknown>;
    const result = { ...defaults };
    if (isExportFormat(stored.format)) {
      result.format = stored.format;
    }
    if (stored.packageOptions && typeof stored.packageOptions === 'object') {
      const options = stored.packageOptions as Record<string, unknown>;
      result.packageOptions = {
        includeAnnotations: options.includeAnnotations === true,
        includeDrawing: options.includeDrawing === true,
        includeHistory: options.includeHistory === true,
      };
    }
    if (typeof stored.fileName === 'string') result.fileName = stored.fileName;
    for (const key of [
      'includeDrawing',
      'pngTransparent',
      'pageRangeEnabled',
      'expandRepeats',
      'measureRangeEnabled',
    ] as const) {
      if (typeof stored[key] === 'boolean') result[key] = stored[key];
    }
    for (const key of [
      'width',
      'pngQuality',
      'pageStart',
      'pageEnd',
      'measureStart',
      'measureEnd',
    ] as const) {
      if (typeof stored[key] === 'number' && Number.isFinite(stored[key]))
        result[key] = stored[key];
    }
    return result;
  } catch {
    return { ...defaults };
  }
}

/** Saves export preferences without interrupting the score page if storage is unavailable. */
export function rememberExportSettings(documentId: string, settings: ExportSettings) {
  try {
    localStorage.setItem(storageKey(documentId), JSON.stringify(settings));
  } catch {
    // Export settings are optional browser state.
  }
}
