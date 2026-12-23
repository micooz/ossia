import { useEffect, useEffectEvent } from 'react';
import type { RefObject } from 'react';

import { wheelZoom } from './useScoreViewport.ts';

/** Send minimap pinches to the score. Single-finger scrolling stays native. */
export function useMinimapZoom(
  panel: RefObject<HTMLDivElement | null>,
  zoom: number,
  onZoom: (value: number) => void,
) {
  const current = useEffectEvent(() => zoom);
  const apply = useEffectEvent(onZoom);
  useEffect(() => {
    const node = panel.current!;
    let pinch: { distance: number; start: number } | undefined;
    let safari: number | undefined;
    function wheel(e: WheelEvent) {
      if ((e.ctrlKey || e.metaKey) && !pinch && safari === undefined)
        apply(wheelZoom(current(), e));
    }
    function touch(e: TouchEvent) {
      const a = e.touches[0],
        b = e.touches[1];
      if (!a || !b || e.touches.length !== 2) {
        pinch = undefined;
        return;
      }
      safari = undefined;
      const distance = Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY);
      if (!distance) return;
      if (!pinch) pinch = { distance, start: current() };
      else apply((pinch.start * distance) / pinch.distance);
    }
    function gesture(raw: Event) {
      if (pinch) return;
      if (raw.type === 'gesturestart') safari = current();
      else if (raw.type === 'gestureend') safari = undefined;
      else if (safari !== undefined) {
        const { scale } = raw as Event & { scale: number };
        if (Number.isFinite(scale) && scale > 0) apply(safari * scale);
      }
    }
    const events = ['touchstart', 'touchmove', 'touchend', 'touchcancel'] as const;
    const gestures = ['gesturestart', 'gesturechange', 'gestureend'];
    // The page capture listener suppresses native browser zoom.
    node.addEventListener('wheel', wheel, { passive: true });
    for (const type of events) node.addEventListener(type, touch, { passive: true });
    for (const type of gestures) node.addEventListener(type, gesture);
    return () => {
      node.removeEventListener('wheel', wheel);
      for (const type of events) node.removeEventListener(type, touch);
      for (const type of gestures) node.removeEventListener(type, gesture);
    };
  }, [panel]);
}
