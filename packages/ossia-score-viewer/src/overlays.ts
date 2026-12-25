import type {
  Drawing,
  DrawingStroke,
  GeometryBounds,
  MeasureDifference,
} from './generated/protocol.ts';
export interface DrawingController {
  drawing: Drawing;
  ready: boolean;
  edit(update: (strokes: DrawingStroke[]) => DrawingStroke[]): void;
}
export interface Mark {
  page: number;
  bounds: GeometryBounds;
  kind: MeasureDifference['kind'];
  missing: boolean;
  index: number;
}
export interface ComparisonOverlay {
  marks: Map<number, Mark[]>;
  focus?: Mark;
}
