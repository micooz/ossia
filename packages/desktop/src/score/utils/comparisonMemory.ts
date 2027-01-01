import type { ScoreLayout } from '@ossia/viewer/utils/scoreLayout.ts';
import { clampZoom } from '@ossia/viewer/utils/scoreLayout.ts';

const prefix = 'ossia:score-comparison:v1:';

/** Per-pane offsets are only meaningful for the same pair of rendered scores. */
export interface ComparisonPaneView {
  layout: ScoreLayout;
  x: number;
  y: number;
}

/** Restorable navigation and viewport state for a single comparison. */
export interface ComparisonViewMemory {
  pair: string;
  position: number;
  zoom: number;
  width: number;
  height: number;
  left: ComparisonPaneView;
  right: ComparisonPaneView;
}

function validPane(value: unknown): value is ComparisonPaneView {
  return (
    !!value &&
    typeof value === 'object' &&
    'layout' in value &&
    (value.layout === 'vertical' || value.layout === 'horizontal') &&
    'x' in value &&
    Number.isFinite(value.x) &&
    'y' in value &&
    Number.isFinite(value.y)
  );
}

/** Recover the selected comparison separately from the single-version view. */
export function readComparison(documentId: string | null, viewedId: string | null) {
  if (!documentId) return null;
  try {
    const saved = JSON.parse(localStorage.getItem(prefix + documentId) ?? 'null');
    if (
      !saved ||
      saved.viewedId !== viewedId ||
      typeof saved.baseId !== 'string' ||
      !saved.baseId ||
      saved.targetId === saved.baseId ||
      typeof saved.targetId !== 'string' ||
      !saved.targetId ||
      saved.targetId === viewedId
    )
      return null;
    const v = saved.view;
    const view: ComparisonViewMemory | undefined =
      v &&
      typeof v.pair === 'string' &&
      Number.isSafeInteger(v.position) &&
      v.position >= 0 &&
      Number.isFinite(v.zoom) &&
      clampZoom(v.zoom) === v.zoom &&
      Number.isFinite(v.width) &&
      Number.isFinite(v.height) &&
      validPane(v.left) &&
      validPane(v.right)
        ? v
        : undefined;
    return { baseId: String(saved.baseId), targetId: String(saved.targetId), view };
  } catch {
    return null;
  }
}

/** An explicit exit removes all comparison state for this document. */
export function rememberComparison(
  documentId: string | null,
  viewedId: string | null,
  selection: { baseId: string; targetId: string } | null,
  view?: ComparisonViewMemory,
) {
  if (!documentId) return;
  try {
    if (selection)
      localStorage.setItem(
        prefix + documentId,
        JSON.stringify({ viewedId, baseId: selection.baseId, targetId: selection.targetId, view }),
      );
    else localStorage.removeItem(prefix + documentId);
  } catch {
    // Browsing remains available when storage is disabled.
  }
}
