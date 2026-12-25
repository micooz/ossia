import { useLayoutEffect, type RefObject } from 'react';

function preventStylusGesture(event: TouchEvent) {
  if (
    event.cancelable &&
    Array.from(event.changedTouches).some(
      (touch) => 'touchType' in touch && touch.touchType === 'stylus',
    )
  )
    event.preventDefault();
}

/** Keep Pencil strokes on a gesture surface from starting iPadOS handwriting. */
export function usePreventStylusHandwriting(
  target: RefObject<HTMLElement | null>,
  enabled: boolean,
) {
  useLayoutEffect(() => {
    const node = target.current;
    if (!node || !enabled) return;
    const events = ['touchstart', 'touchmove', 'touchend'] as const;
    for (const type of events)
      node.addEventListener(type, preventStylusGesture, { passive: false });
    return () => {
      for (const type of events) node.removeEventListener(type, preventStylusGesture);
    };
  }, [target, enabled]);
}
