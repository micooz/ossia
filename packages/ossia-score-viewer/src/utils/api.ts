import type {
  RenderGeometry,
  ScorePlayback,
  Locator,
  SelectionTarget,
} from '../generated/protocol.ts';
/** Immutable resources shared by the interactive score and its minimap. */
export interface ScoreSource {
  geometry(key: string): Promise<RenderGeometry>;
  playback(key: string): Promise<ScorePlayback>;
  page(key: string, page: number, signal: AbortSignal): Promise<Blob>;
}
export const locatorKey = (l: Locator) =>
  `${l.staffIndex}:${l.measureStart}:${l.measureEnd}:${l.voice ?? ''}`;
export const selectionKey = (target: SelectionTarget) =>
  target.kind === 'measure'
    ? `measure:${locatorKey(target.locator)}`
    : `element:${target.elementId}`;
