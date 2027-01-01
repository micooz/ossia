import { useCallback, useLayoutEffect, useRef } from 'react';

import {
  readComparison,
  rememberComparison,
  type ComparisonPaneView,
} from '../utils/comparisonMemory.ts';
import type { ComparisonSession } from './useComparison.ts';

/** Keep live pan updates out of React state and flush them before leaving the score. */
export function useComparisonMemory(session: ComparisonSession, zoom: number) {
  const { documentId, viewedId, targetId, pair, data, active } = session;
  const views = useRef<Partial<Record<'left' | 'right', ComparisonPaneView>>>({});
  const timer = useRef<number | undefined>(undefined);
  const flush = useCallback(() => {
    clearTimeout(timer.current);
    timer.current = undefined;
    const { left, right } = views.current;
    if (!pair || !data || !zoom || !left || !right) return;
    // An explicit exit or a newer comparison in a second tab wins over cleanup.
    const saved = readComparison(documentId, viewedId);
    if (!saved || saved.targetId !== targetId) return;
    rememberComparison(documentId, viewedId, saved, {
      pair,
      position: active,
      zoom,
      left,
      right,
      width: window.innerWidth,
      height: window.innerHeight,
    });
  }, [documentId, viewedId, targetId, pair, data, active, zoom]);
  const latest = useRef(flush);
  const schedule = useCallback(() => {
    clearTimeout(timer.current);
    timer.current = window.setTimeout(() => latest.current(), 150);
  }, []);
  useLayoutEffect(() => {
    latest.current = flush;
    schedule();
  }, [flush, schedule]);
  useLayoutEffect(() => {
    const save = () => latest.current();
    window.addEventListener('pagehide', save);
    return () => {
      window.removeEventListener('pagehide', save);
      save();
    };
  }, []);
  return useCallback(
    (side: 'left' | 'right', view: ComparisonPaneView) => {
      views.current[side] = view;
      schedule();
    },
    [schedule],
  );
}
