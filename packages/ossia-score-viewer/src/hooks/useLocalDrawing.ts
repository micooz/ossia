import { useEffect, useRef, useState } from 'react';

import type { Drawing } from '../generated/protocol.ts';
import type { DrawingController } from '../overlays.ts';

function readDrawing(key: string): Drawing {
  const raw = localStorage.getItem(key);
  if (!raw) return { revision: 0, strokes: [] };
  const drawing: Drawing = JSON.parse(raw);
  if (
    !Number.isInteger(drawing.revision) ||
    !Array.isArray(drawing.strokes) ||
    !drawing.strokes.every(
      (stroke) =>
        Number.isInteger(stroke.page) &&
        Number.isFinite(stroke.width) &&
        Array.isArray(stroke.points) &&
        stroke.points.every((point) => Number.isFinite(point.x) && Number.isFinite(point.y)),
    )
  )
    throw new Error('Invalid drawing');
  return drawing;
}

function load(key: string) {
  try {
    return { drawing: readDrawing(key), failed: false };
  } catch {
    return { drawing: { revision: 0, strokes: [] }, failed: true };
  }
}

/** Store page-relative strokes separately for each published layout. */
export function useLocalDrawing(viewKey: string) {
  const pending = useRef<Parameters<DrawingController['edit']>[0][]>([]);
  const key = 'ossia:drawing:' + viewKey;
  const [{ drawing, failed }, setState] = useState(() => load(key));
  useEffect(() => {
    if (failed) return;
    const refresh = (event: StorageEvent) => {
      if (!pending.current.length && (event.key === key || event.key === null)) setState(load(key));
    };
    window.addEventListener('storage', refresh);
    return () => window.removeEventListener('storage', refresh);
  }, [key, failed]);

  const controller: DrawingController = {
    ready: true,
    drawing,
    edit(update) {
      // Replay unsaved edits on the latest snapshot, including changes from other tabs.
      const latest = load(key);
      pending.current.push(update);
      if (latest.failed) {
        setState({ drawing: { ...drawing, strokes: update(drawing.strokes) }, failed: true });
        return;
      }
      const strokes = pending.current.reduce((items, edit) => edit(items), latest.drawing.strokes);
      const next = { revision: latest.drawing.revision + 1, strokes };
      try {
        if (strokes.length) localStorage.setItem(key, JSON.stringify(next));
        else localStorage.removeItem(key);
        pending.current = [];
      } catch {
        setState({ drawing: next, failed: true });
        return;
      }
      setState({ drawing: next, failed: false });
    },
  };
  return { controller, failed };
}
