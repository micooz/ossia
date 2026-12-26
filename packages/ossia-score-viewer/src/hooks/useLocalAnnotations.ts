import { useEffect, useRef, useState } from 'react';

import type { SelectionAnnotation } from '../generated/protocol.ts';

function validAnnotation(item: SelectionAnnotation) {
  return (
    typeof item.id === 'string' &&
    typeof item.text === 'string' &&
    Array.isArray(item.targets) &&
    item.targets.every((target) => {
      if (target.kind === 'element') return typeof target.elementId === 'string';
      if (target.kind !== 'measure') return false;
      const { staffIndex, measureStart, measureEnd, voice } = target.locator;
      return (
        [staffIndex, measureStart, measureEnd].every(Number.isInteger) &&
        (voice === null || typeof voice === 'string')
      );
    }) &&
    Array.isArray(item.boxes) &&
    item.boxes.every(
      ({ page, bounds, pin }) =>
        Number.isInteger(page) &&
        typeof pin === 'boolean' &&
        [bounds.x0, bounds.y0, bounds.x1, bounds.y1].every(Number.isFinite),
    )
  );
}

function load(key: string): { annotations: SelectionAnnotation[]; failed: boolean } {
  try {
    const raw = localStorage.getItem(key);
    const annotations: SelectionAnnotation[] = raw === null ? [] : JSON.parse(raw);
    if (!Array.isArray(annotations) || !annotations.every(validAnnotation))
      throw new Error('Invalid annotations');
    return { annotations, failed: false };
  } catch {
    return { annotations: [], failed: true };
  }
}

/** Keep annotation targets and marquee coordinates scoped to one published revision. */
export function useLocalAnnotations(viewKey: string) {
  const pending = useRef(new Map<string, SelectionAnnotation | null>());
  const key = 'ossia:annotations:' + viewKey;
  const [{ annotations, failed }, setState] = useState(() => load(key));
  useEffect(() => {
    // Preserve unsaved edits until the next successful write.
    if (failed) return;
    function refresh(event: StorageEvent) {
      if (event.key === key || event.key === null) setState(load(key));
    }
    window.addEventListener('storage', refresh);
    return () => window.removeEventListener('storage', refresh);
  }, [key, failed]);

  function save(next: SelectionAnnotation[]) {
    // Replay only locally changed groups over the latest snapshot from other tabs.
    const before = new Map(annotations.map((item) => [item.id, item]));
    for (const item of next) {
      if (before.get(item.id) !== item) pending.current.set(item.id, item);
      before.delete(item.id);
    }
    for (const id of before.keys()) pending.current.set(id, null);

    const latest = load(key);
    if (latest.failed) {
      setState({ annotations: next, failed: true });
      return;
    }
    const merged = new Map(latest.annotations.map((item) => [item.id, item]));
    for (const [id, item] of pending.current) {
      if (item) merged.set(id, item);
      else merged.delete(id);
    }
    const saved = [...merged.values()];
    try {
      if (saved.length) localStorage.setItem(key, JSON.stringify(saved));
      else localStorage.removeItem(key);
      pending.current.clear();
      setState({ annotations: saved, failed: false });
    } catch {
      setState({ annotations: next, failed: true });
    }
  }
  return { annotations, save, failed };
}
