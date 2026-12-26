import type {
  Drawing,
  GeometryBounds,
  RenderGeometry,
  SelectionAnnotation,
} from './generated/protocol.ts';
import type { StoredScoreView } from './hooks/useScoreViewMemory.ts';
import type { StoredLoop } from './utils/loopMemory.ts';
import type { TempoPreferences } from './utils/tempoMemory.ts';

/** Browser keys are retained so local hosts can migrate previous preferences once. */
export interface ScoreMemoryStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** User data bound to a published score. No transport or transient tool state. */
export interface ScoreMemorySnapshot {
  sourceHash: string;
  geometryHash: string;
  annotations: SelectionAnnotation[];
  drawing: Drawing;
  view: StoredScoreView;
  loop: StoredLoop | null;
  tempo: TempoPreferences;
  minimap: boolean;
}

/** Same ordered integer coordinates as ossia_score::geometry_fingerprint. */
export async function geometryFingerprint(geometry: RenderGeometry) {
  const box = (b: GeometryBounds) => [b.x0, b.y0, b.x1, b.y1].map((n) => Math.round(n * 1000));
  const pages = geometry.pages.map((page) => [
    page.page,
    page.viewBox ? box(page.viewBox) : null,
    page.regions.map((r) => [
      r.locator.staffIndex,
      r.locator.measureStart,
      r.locator.measureEnd,
      box(r.bounds),
    ]),
    page.elements.map((e) => [e.region.elementKind, box(e.bounds)]),
  ]);
  const hash = await crypto.subtle.digest(
    'SHA-256',
    new TextEncoder().encode(JSON.stringify(pages)),
  );
  return Array.from(new Uint8Array(hash), (byte) => byte.toString(16).padStart(2, '0')).join('');
}
