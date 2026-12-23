import { useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';

import { edgeSpeed, followStep } from '../utils/minimapGeometry.ts';
import type { ScoreLayout } from '../utils/scoreLayout.ts';

/** Let a held drag drive both canvases, or let the score drive only the minimap. */
export function useMinimapScroll(
  panel: RefObject<HTMLDivElement | null>,
  layout: ScoreLayout,
  move: (x: number, y: number) => void,
) {
  const animation = useRef<number | null>(null);
  const motion = useRef<
    | { kind: 'follow'; target: number; position: number }
    | { kind: 'drag'; speed: number; position: number }
    | null
  >(null);
  const axis = layout === 'vertical' ? 'scrollTop' : 'scrollLeft';
  const dimension = layout === 'vertical' ? 'clientHeight' : 'clientWidth';
  function stop() {
    if (animation.current !== null) cancelAnimationFrame(animation.current);
    animation.current = null;
    motion.current = null;
  }
  useLayoutEffect(() => stop, []);
  function start() {
    if (animation.current !== null) return;
    let last = performance.now();
    function tick(time: number) {
      const root = panel.current;
      const active = motion.current;
      if (!active || !root) return stop();
      const dt = Math.min(40, Math.max(0, time - last));
      last = time;
      const side = root[dimension];
      if (active.kind === 'follow') {
        active.position = followStep(active.position, active.target, side, dt);
        root[axis] = active.position;
        if (active.position === active.target) return stop();
      } else {
        const limit = (layout === 'vertical' ? root.scrollHeight : root.scrollWidth) - side;
        active.position = Math.max(
          0,
          Math.min(limit, active.position + (active.speed * dt) / 1000),
        );
        const before = root[axis];
        root[axis] = active.position;
        // Use the browser's actual scroll delta, including rounding and end stops.
        const change = root[axis] - before;
        if (change) move(layout === 'horizontal' ? change : 0, layout === 'vertical' ? change : 0);
        // The first frame timestamp can precede the pointer event. A zero time
        // step at the opposite edge must not cancel a newly started drag.
        if (active.speed < 0 ? active.position === 0 : active.position === limit) return stop();
      }
      animation.current = requestAnimationFrame(tick);
    }
    animation.current = requestAnimationFrame(tick);
  }
  function follow(target: number, immediate: boolean) {
    const root = panel.current!;
    if (motion.current?.kind === 'follow') {
      motion.current.target = target;
      return;
    }
    if (Math.abs(root[axis] - target) < 0.5) return;
    if (
      immediate ||
      window.matchMedia('(prefers-reduced-motion: reduce)').matches ||
      Math.abs(root[axis] - target) > root[dimension]
    ) {
      root[axis] = target;
      return;
    }
    motion.current = { kind: 'follow', target, position: root[axis] };
    start();
  }
  function edge(x: number, y: number) {
    const root = panel.current!;
    const bounds = root.getBoundingClientRect();
    const speed = edgeSpeed(
      layout === 'vertical' ? y - bounds.top : x - bounds.left,
      root[dimension],
    );
    if (!speed) return stop();
    if (motion.current?.kind === 'drag') motion.current.speed = speed;
    else motion.current = { kind: 'drag', speed, position: root[axis] };
    start();
  }
  return { stop, edge, follow };
}
