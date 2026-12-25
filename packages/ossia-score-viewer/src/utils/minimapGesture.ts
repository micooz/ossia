interface Point {
  x: number;
  y: number;
}
interface Gesture extends Point {
  id: number;
  mode: 'frame' | 'jump' | 'browse';
  moving: boolean;
}

/** A touch starting outside the frame reserves motion for native scrolling. */
export function startMinimapGesture(
  id: number,
  point: Point,
  inside: boolean,
  pointerType: string,
): Gesture {
  return {
    id,
    ...point,
    mode: inside ? 'frame' : pointerType === 'touch' ? 'browse' : 'jump',
    moving: false,
  };
}

type Action = { type: 'center' | 'pan'; point: Point };

/** Ignore taps' small movements and retain the original grab offset during a drag. */
export function moveMinimapGesture(gesture: Gesture, point: Point): Action | undefined {
  const delta = { x: point.x - gesture.x, y: point.y - gesture.y };
  if (!gesture.moving && Math.hypot(delta.x, delta.y) < 4) return;
  const first = !gesture.moving;
  gesture.moving = true;
  gesture.x = point.x;
  gesture.y = point.y;
  if (gesture.mode === 'browse') return;
  if (first && gesture.mode === 'jump') return { type: 'center', point };
  return { type: 'pan', point: delta };
}
